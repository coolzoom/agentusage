use security_framework::item::{ItemClass, ItemSearchOptions, Limit, SearchResult};
use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const OWN_SERVICE: &str = "com.agentusage.app";

static CACHE: LazyLock<Mutex<HashMap<String, Option<Vec<u8>>>>> = LazyLock::new(Default::default);

/// Reads a third-party generic password. Results (including denials) are cached for the
/// process lifetime so background refreshes never re-prompt; `clear_cache` resets this.
pub fn read(service: &str, account: Option<&str>) -> Option<Vec<u8>> {
    let key = format!("{service}\u{0}{}", account.unwrap_or(""));
    if let Some(v) = CACHE.lock().unwrap().get(&key) {
        return v.clone();
    }
    let mut opts = ItemSearchOptions::new();
    opts.class(ItemClass::generic_password()).service(service).load_data(true).limit(Limit::Max(1));
    if let Some(a) = account {
        opts.account(a);
    }
    let v = opts.search().ok().and_then(|rs| {
        rs.into_iter().find_map(|r| match r {
            SearchResult::Data(d) => Some(d),
            _ => None,
        })
    });
    CACHE.lock().unwrap().insert(key, v.clone());
    v
}

pub fn read_string(service: &str, account: Option<&str>) -> Option<String> {
    read(service, account).and_then(|b| String::from_utf8(b).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn clear_cache() {
    CACHE.lock().unwrap().clear();
}

pub fn get_own(name: &str) -> Option<String> {
    get_generic_password(OWN_SERVICE, name).ok().and_then(|b| String::from_utf8(b).ok()).filter(|s| !s.is_empty())
}

pub fn set_own(name: &str, value: &str) -> anyhow::Result<()> {
    if value.trim().is_empty() {
        let _ = delete_generic_password(OWN_SERVICE, name);
        return Ok(());
    }
    set_generic_password(OWN_SERVICE, name, value.trim().as_bytes())?;
    Ok(())
}
