use super::{keychain, vscdb};
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use std::path::{Path, PathBuf};

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

pub struct Store {
    pub label: &'static str,
    pub service: &'static str,
    pub account: Option<&'static str>,
    pub root: &'static str,
    pub profiles: bool,
}

pub const BROWSERS: &[Store] = &[
    Store { label: "Chrome", service: "Chrome Safe Storage", account: Some("Chrome"), root: "Google/Chrome", profiles: true },
    Store { label: "Edge", service: "Microsoft Edge Safe Storage", account: None, root: "Microsoft Edge", profiles: true },
    Store { label: "Brave", service: "Brave Safe Storage", account: None, root: "BraveSoftware/Brave-Browser", profiles: true },
    Store { label: "Arc", service: "Arc Safe Storage", account: None, root: "Arc/User Data", profiles: true },
];

pub fn derive_key(password: &[u8]) -> [u8; 16] {
    let mut key = [0u8; 16];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(password, b"saltysalt", 1003, &mut key);
    key
}

pub fn safe_storage_key(service: &str, account: Option<&str>) -> Option<[u8; 16]> {
    keychain::read(service, account).map(|p| derive_key(&p))
}

/// Decrypts a Chromium/Electron `v10`/`v11` blob. `strip_hash` drops the 32-byte
/// SHA-256(host) prefix used by cookie DB schema >= 24.
pub fn decrypt(enc: &[u8], key: &[u8; 16], strip_hash: bool) -> Option<Vec<u8>> {
    let body = enc.strip_prefix(b"v10").or_else(|| enc.strip_prefix(b"v11"))?;
    let mut buf = body.to_vec();
    let out = Aes128CbcDec::new(key.into(), &[b' '; 16].into()).decrypt_padded_mut::<Pkcs7>(&mut buf).ok()?.to_vec();
    Some(if strip_hash && out.len() > 32 { out[32..].to_vec() } else { out })
}

pub struct Cookie {
    pub host: String,
    pub name: String,
    pub value: String,
}

fn profile_dirs(store: &Store) -> Vec<PathBuf> {
    let root = vscdb::app_support(store.root);
    if !store.profiles {
        return vec![root];
    }
    let mut v: Vec<PathBuf> = std::fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            n == "Default" || n.starts_with("Profile ")
        })
        .collect();
    v.sort();
    v
}

fn cookie_db(dir: &Path) -> Option<PathBuf> {
    [dir.join("Network/Cookies"), dir.join("Cookies")].into_iter().find(|p| p.exists())
}

fn host_matches(host: &str, domain: &str) -> bool {
    let h = host.trim_start_matches('.');
    h == domain || h.ends_with(&format!(".{domain}"))
}

/// Reads cookies for `domain` from one cookie DB. Keychain is only touched when matching
/// encrypted rows exist.
pub fn read_cookies(db: &Path, store_service: &str, store_account: Option<&str>, domain: &str) -> Vec<Cookie> {
    let Some(c) = vscdb::open_readonly(db) else { return vec![] };
    let version: i64 = c.query_row("select value from meta where key='version'", [], |r| r.get::<_, String>(0)).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let like = format!("%{domain}");
    let Ok(mut stmt) = c.prepare("select host_key, name, value, encrypted_value from cookies where host_key like ?1") else { return vec![] };
    let rows: Vec<(String, String, String, Vec<u8>)> = stmt
        .query_map([like], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Vec<u8>>(3)?)))
        .map(|it| it.flatten().filter(|r| host_matches(&r.0, domain)).collect())
        .unwrap_or_default();
    if rows.is_empty() {
        return vec![];
    }
    let mut key = None;
    rows.into_iter()
        .filter_map(|(host, name, value, enc)| {
            let value = if !value.is_empty() {
                value
            } else {
                if key.is_none() {
                    key = Some(safe_storage_key(store_service, store_account));
                }
                let k = key.as_ref()?.as_ref()?;
                String::from_utf8(decrypt(&enc, k, version >= 24)?).ok()?
            };
            Some(Cookie { host, name, value })
        })
        .collect()
}

/// First browser profile holding any cookie for `domain` (optionally requiring `must_have`).
pub fn find_cookies(domain: &str, must_have: Option<&str>) -> Option<(Vec<Cookie>, String)> {
    for store in BROWSERS {
        for dir in profile_dirs(store) {
            let Some(db) = cookie_db(&dir) else { continue };
            let cookies = read_cookies(&db, store.service, store.account, domain);
            if cookies.is_empty() || must_have.is_some_and(|n| !cookies.iter().any(|c| c.name == n)) {
                continue;
            }
            let profile = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            return Some((cookies, format!("{} {}", store.label, profile)));
        }
    }
    None
}

pub fn header(cookies: &[Cookie]) -> String {
    cookies.iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ")
}

pub fn get<'a>(cookies: &'a [Cookie], name: &str) -> Option<&'a str> {
    cookies.iter().find(|c| c.name == name).map(|c| c.value.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;
    type Enc = cbc::Encryptor<aes::Aes128>;

    #[test]
    fn roundtrip_v10_with_hash() {
        let key = derive_key(b"peanuts");
        let mut plain = vec![7u8; 32];
        plain.extend_from_slice(b"session=abc");
        let mut buf = plain.clone();
        buf.resize(plain.len() + 16, 0);
        let ct = Enc::new(&key.into(), &[b' '; 16].into()).encrypt_padded_mut::<Pkcs7>(&mut buf, plain.len()).unwrap().to_vec();
        let mut blob = b"v10".to_vec();
        blob.extend(ct);
        assert_eq!(decrypt(&blob, &key, true).unwrap(), b"session=abc");
        assert_eq!(decrypt(&blob, &key, false).unwrap(), plain);
        assert!(decrypt(b"xx", &key, false).is_none());
    }

    #[test]
    fn host_matching() {
        assert!(host_matches(".claude.ai", "claude.ai"));
        assert!(host_matches("www.trae.cn", "trae.cn"));
        assert!(!host_matches("notclaude.ai", "claude.ai"));
    }
}
