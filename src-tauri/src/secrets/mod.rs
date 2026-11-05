pub mod chromium;
pub mod keychain;
pub mod vscdb;

use base64::Engine;

/// Decodes the (unverified) payload of a JWT.
pub fn jwt_claims(token: &str) -> Option<serde_json::Value> {
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Reads and decrypts a VS Code `SecretStorage` entry (Electron safeStorage, stored in
/// state.vscdb as `{"type":"Buffer","data":[...]}`) whose key contains `key_part`.
pub fn vscode_secret(app: &str, key_part: &str) -> Option<String> {
    let c = vscdb::open_readonly(&vscdb::global_state_db(app))?;
    let raw: String = c
        .query_row("select value from ItemTable where key like ?1 limit 1", [format!("secret://%{key_part}%")], |r| {
            r.get::<_, String>(0).or_else(|_| r.get::<_, Vec<u8>>(0).map(|b| String::from_utf8_lossy(&b).into_owned()))
        })
        .ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let enc: Vec<u8> = v["data"].as_array()?.iter().filter_map(|x| x.as_u64().map(|b| b as u8)).collect();
    let service = format!("{app} Safe Storage");
    [format!("{app} Key"), app.to_string()].iter().find_map(|acc| {
        let key = chromium::safe_storage_key(&service, Some(acc))?;
        String::from_utf8(chromium::decrypt(&enc, &key, false)?).ok()
    })
}

pub fn jwt_expired(token: &str) -> bool {
    jwt_claims(token).and_then(|c| c["exp"].as_i64()).is_some_and(|exp| exp < chrono::Utc::now().timestamp() + 60)
}
