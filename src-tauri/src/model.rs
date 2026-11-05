use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindowKind {
    Session,
    Daily,
    Weekly,
    Monthly,
    BillingCycle,
    Pack,
    Balance,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Percent,
    Credits,
    Requests,
    Usd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageWindow {
    pub label: String,
    pub kind: WindowKind,
    pub unit: Unit,
    pub used: Option<f64>,
    pub limit: Option<f64>,
    pub used_percent: Option<f64>,
    pub resets_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl UsageWindow {
    pub fn percent(label: &str, kind: WindowKind, used_percent: f64, resets_at: Option<DateTime<Utc>>) -> Self {
        Self { label: label.into(), kind, unit: Unit::Percent, used: None, limit: None, used_percent: Some(used_percent.clamp(0.0, 100.0)), resets_at, note: None }
    }

    pub fn amount(label: &str, kind: WindowKind, unit: Unit, used: f64, limit: Option<f64>, resets_at: Option<DateTime<Utc>>) -> Self {
        let used_percent = limit.filter(|l| *l > 0.0).map(|l| (used / l * 100.0).clamp(0.0, 100.0));
        Self { label: label.into(), kind, unit, used: Some(used), limit, used_percent, resets_at, note: None }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "message", rename_all = "snake_case")]
pub enum Status {
    Ok,
    Stale(String),
    NotLoggedIn(String),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderUsage {
    pub id: String,
    pub name: String,
    pub account: Option<String>,
    pub plan: Option<String>,
    pub source: Option<String>,
    pub status: Status,
    pub windows: Vec<UsageWindow>,
    pub updated_at: DateTime<Utc>,
}

impl ProviderUsage {
    pub fn new(id: &str, name: &str) -> Self {
        Self { id: id.into(), name: name.into(), account: None, plan: None, source: None, status: Status::Ok, windows: vec![], updated_at: Utc::now() }
    }

    pub fn status(mut self, s: Status) -> Self {
        self.status = s;
        self
    }

    pub fn max_used_percent(&self) -> Option<f64> {
        self.windows.iter().filter(|w| !matches!(w.kind, WindowKind::Pack | WindowKind::Balance)).filter_map(|w| w.used_percent).fold(None, |a, b| Some(a.map_or(b, |a: f64| a.max(b))))
    }
}

pub fn ts(secs: i64) -> Option<DateTime<Utc>> {
    (secs > 0).then(|| DateTime::from_timestamp(secs, 0)).flatten()
}

pub fn ts_ms(ms: i64) -> Option<DateTime<Utc>> {
    (ms > 0).then(|| DateTime::from_timestamp_millis(ms)).flatten()
}

pub fn parse_time(v: &serde_json::Value) -> Option<DateTime<Utc>> {
    match v {
        serde_json::Value::Number(n) => {
            let x = n.as_f64()?;
            if x > 1e12 { ts_ms(x as i64) } else { ts(x as i64) }
        }
        serde_json::Value::String(s) => {
            if let Ok(n) = s.parse::<f64>() {
                return parse_time(&serde_json::json!(n));
            }
            DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc)).or_else(|| {
                chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok().map(|n| {
                    n.and_local_timezone(chrono::Local).single().map(|d| d.with_timezone(&Utc)).unwrap_or_else(|| n.and_utc())
                })
            })
        }
        _ => None,
    }
}

pub fn num(v: &serde_json::Value) -> Option<f64> {
    match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.parse().ok(),
        _ => None,
    }
}
