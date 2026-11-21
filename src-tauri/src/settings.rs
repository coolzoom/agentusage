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
    /// Floating ball row anchor in logical points: (left edge, vertical center).
    pub ball_anchor: Option<(f64, f64)>,
    /// Session watchdog.
    pub monitor: MonitorSettings,
    /// Ball click punishment: "whip" | "slap" | "spank" | "random".
    pub whip_action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorSettings {
    pub enabled: bool,
    /// Agent ids being watched (per-agent on/off).
    pub watched: Vec<String>,
    /// Agents allowed to auto-inject the nudge text. Others only notify.
    pub auto_nudge: Vec<String>,
    /// Scan interval seconds.
    pub interval_secs: u64,
    /// No-activity threshold (minutes) before a session is suspicious.
    pub stall_minutes: u64,
    /// Grace period before the pending auto-nudge fires.
    pub nudge_delay_secs: u64,
    /// Text sent to the stalled session.
    pub nudge_text: String,
    /// Max nudges per stall episode.
    pub max_nudges: u32,
    /// Minutes to wait before nudging the same session again.
    pub cooldown_minutes: u64,
}

impl Default for MonitorSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            watched: vec!["devin".into(), "claude".into(), "codex".into()],
            auto_nudge: vec!["devin".into(), "claude".into(), "codex".into()],
            interval_secs: 30,
            stall_minutes: 3,
            nudge_delay_secs: 60,
            nudge_text: "continue".into(),
            max_nudges: 3,
            cooldown_minutes: 10,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { disabled: vec![], refresh_minutes: 5, trae_region: "auto".into(), show_tray_percent: true, pin_panel: true, panel_height: None, panel_width: None, order: vec![], ball_anchor: None, monitor: MonitorSettings::default(), whip_action: "whip".into() }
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
