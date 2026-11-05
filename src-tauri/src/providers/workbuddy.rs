use super::{codebuddy, finish, FResult, FetchError};
use crate::model::{ProviderUsage, Status, Unit, UsageWindow, WindowKind};
use crate::secrets::vscdb;
use crate::settings::Settings;
use chrono::{DateTime, Datelike, Local, TimeZone, Utc};
use serde_json::Value;

fn home(p: &str) -> std::path::PathBuf {
    dirs::home_dir().unwrap_or_default().join(p)
}

/// WorkBuddy desktop keeps the account id in plaintext; the tokens themselves are encrypted at rest.
fn local_account() -> Option<String> {
    let raw = std::fs::read(vscdb::app_support("CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info")).ok()?;
    let v: Value = serde_json::from_slice(&raw).ok()?;
    v["account"]["uin"].as_str().filter(|s| !s.is_empty()).map(|u| format!("uin {u}"))
}

fn local_midnight(d: chrono::NaiveDate) -> Option<DateTime<Utc>> {
    Local.from_local_datetime(&d.and_hms_opt(0, 0, 0)?).earliest().map(|t| t.with_timezone(&Utc))
}

/// Sums per-session credit charges from `~/.workbuddy/workbuddy.db` (attributed to each session's last update).
pub fn local_spend(rows: &[(i64, String)], now: DateTime<Local>) -> (f64, f64) {
    let today = local_midnight(now.date_naive()).map(|t| t.timestamp_millis()).unwrap_or(0);
    let month = now.date_naive().with_day(1).and_then(local_midnight).map(|t| t.timestamp_millis()).unwrap_or(0);
    rows.iter().fold((0.0, 0.0), |(d, m), (ts, json)| {
        let sum: f64 = serde_json::from_str::<serde_json::Map<String, Value>>(json).map(|o| o.values().filter_map(Value::as_f64).sum()).unwrap_or(0.0);
        (if *ts >= today { d + sum } else { d }, if *ts >= month { m + sum } else { m })
    })
}

fn local_windows() -> Vec<UsageWindow> {
    let Some(c) = vscdb::open_readonly(&home(".workbuddy/workbuddy.db")) else { return vec![] };
    let now = Local::now();
    let month_start = now.date_naive().with_day(1).and_then(local_midnight).map(|t| t.timestamp_millis()).unwrap_or(0);
    let rows: Vec<(i64, String)> = c
        .prepare("select updated_at, credit_json from session_usage where updated_at >= ?1 and credit_json is not null")
        .and_then(|mut st| st.query_map([month_start], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .unwrap_or_default();
    let (day, month) = local_spend(&rows, now);
    let tomorrow = now.date_naive().succ_opt().and_then(local_midnight);
    let next_month = now.date_naive().with_day(1).and_then(|d| d.checked_add_months(chrono::Months::new(1))).and_then(local_midnight);
    vec![
        UsageWindow::amount("本机今日消耗", WindowKind::Daily, Unit::Credits, day, None, tomorrow).with_note("本地统计"),
        UsageWindow::amount("本机本月消耗", WindowKind::Monthly, Unit::Credits, month, None, next_month).with_note("本地统计"),
    ]
}

pub async fn fetch(http: &reqwest::Client, s: &Settings) -> ProviderUsage {
    let mut base = ProviderUsage::new("workbuddy", "WorkBuddy");
    base.account = local_account();
    let r = run(http, s, &mut base).await;
    let local = local_windows();
    let mut u = finish(base, r);
    if !local.is_empty() {
        if let Status::NotLoggedIn(m) = &u.status {
            u.status = Status::Stale(format!("仅本机统计。{m}"));
        }
        u.windows.extend(local);
    }
    u
}

async fn run(http: &reqwest::Client, s: &Settings, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    let (token, src) = codebuddy::shared_token(s)
        .ok_or_else(|| FetchError::Auth("WorkBuddy 本地 token 已加密无法读取；剩余额度需在设置粘贴 Access Token（workbuddy.cn 套餐与用量 页请求头 Authorization，与 CodeBuddy 通用）".into()))?;
    base.source = Some(src);
    if let Some(a) = codebuddy::account_from_token(&token) {
        base.account = Some(a);
    }
    let bearer = format!("Bearer {token}");
    codebuddy::query(http, "workbuddy.cn", ("Authorization", &bearer), false, base.clone()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_local_spend() {
        let now = Local.with_ymd_and_hms(2026, 11, 6, 10, 0, 0).unwrap();
        let today = Local.with_ymd_and_hms(2026, 11, 6, 9, 0, 0).unwrap().timestamp_millis();
        let earlier = Local.with_ymd_and_hms(2026, 11, 2, 9, 0, 0).unwrap().timestamp_millis();
        let rows = vec![(today, r#"{"a":1.5,"b":2}"#.to_string()), (earlier, r#"{"c":10}"#.to_string())];
        let (d, m) = local_spend(&rows, now);
        assert!((d - 3.5).abs() < 1e-9);
        assert!((m - 13.5).abs() < 1e-9);
    }
}
