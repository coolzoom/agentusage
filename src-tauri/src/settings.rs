use crate::secrets::keychain;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub disabled: Vec<String>,
    pub refresh_minutes: u64,
    /// "auto" | "cn" | "global"
    pub trae_region: String,
    pub show_tray_percent: bool,
    /// Keep the panel open when it loses focus.
    pub pin_panel: bool,
    /// Last panel height in logical points (user-resized).
    pub panel_height: Option<f64>,
    /// Last panel width in logical points (user-resized).
    pub panel_width: Option<f64>,
    /// User-chosen display order of provider ids; unknown/new providers go last.
    pub order: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { disabled: vec![], refresh_minutes: 5, trae_region: "auto".into(), show_tray_percent: true, pin_panel: true, panel_height: None, panel_width: None, order: vec![] }
    }
}

fn path() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join("Library/Application Support/com.agentusage.app/settings.json")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let p = path();
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(p, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn ordered_ids(&self) -> Vec<&'static str> {
        let all = crate::providers::PROVIDERS.iter().map(|p| p.0);
        let mut ids: Vec<&'static str> = self.order.iter().filter_map(|o| all.clone().find(|id| id == o)).collect();
        let rest: Vec<&'static str> = all.filter(|id| !ids.contains(id)).collect();
        ids.extend(rest);
        ids
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        !self.disabled.iter().any(|d| d == id)
    }

    /// Manually pasted token for a provider (stored in the login Keychain, never on disk).
    pub fn manual_token(&self, id: &str) -> Option<String> {
        keychain::get_own(&format!("{id}.token"))
    }
}

pub fn token_flags() -> HashMap<String, bool> {
    crate::providers::PROVIDERS.iter().map(|(id, _)| (id.to_string(), keychain::get_own(&format!("{id}.token")).is_some())).collect()
}
