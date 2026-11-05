use super::{check, finish, FResult, FetchError};
use crate::model::{num, ts, ProviderUsage, Unit, UsageWindow, WindowKind};
use crate::secrets::jwt_claims;
use serde_json::Value;

pub fn window_label(secs: i64) -> (String, WindowKind) {
    match secs {
        0 => ("窗口".into(), WindowKind::Session),
        s if s <= 6 * 3600 => (format!("{} 小时", (s as f64 / 3600.0).round()), WindowKind::Session),
        s if s <= 86400 => ("每日".into(), WindowKind::Daily),
        s if s <= 8 * 86400 => ("每周".into(), WindowKind::Weekly),
        _ => ("每月".into(), WindowKind::Monthly),
    }
}

pub fn parse(v: &Value, base: ProviderUsage) -> ProviderUsage {
    let mut u = base;
    if u.plan.is_none() {
        u.plan = v["plan_type"].as_str().map(str::to_string);
    }
    let rl = &v["rate_limit"];
    for key in ["primary_window", "secondary_window"] {
        let w = &rl[key];
        if w.is_null() {
            continue;
        }
        let (label, kind) = window_label(w["limit_window_seconds"].as_i64().unwrap_or(0));
        let reset = w["reset_at"].as_i64().and_then(ts).or_else(|| w["reset_after_seconds"].as_i64().and_then(|s| ts(chrono::Utc::now().timestamp() + s)));
        u.windows.push(UsageWindow::percent(&label, kind, num(&w["used_percent"]).unwrap_or(0.0), reset));
    }
    if let Some(extra) = v["additional_rate_limits"].as_array() {
        for e in extra {
            let name = e["limit_name"].as_str().or(e["metered_feature"].as_str()).unwrap_or("附加");
            for key in ["primary_window", "secondary_window"] {
                let w = &e["rate_limit"][key];
                if w.is_null() {
                    continue;
                }
                let (label, kind) = window_label(w["limit_window_seconds"].as_i64().unwrap_or(0));
                u.windows.push(UsageWindow::percent(&format!("{name} {label}"), kind, num(&w["used_percent"]).unwrap_or(0.0), w["reset_at"].as_i64().and_then(ts)));
            }
        }
    }
    let c = &v["credits"];
    if c["has_credits"].as_bool() == Some(true) && c["unlimited"].as_bool() != Some(true) {
        if let Some(b) = num(&c["balance"]) {
            u.windows.push(UsageWindow::amount("Credits 余额", WindowKind::Balance, Unit::Credits, b, None, None));
        }
    }
    u
}

pub async fn fetch(http: &reqwest::Client) -> ProviderUsage {
    let mut base = ProviderUsage::new("codex", "ChatGPT Codex");
    let r = run(http, &mut base).await;
    finish(base, r)
}

async fn run(http: &reqwest::Client, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    let home = std::env::var("CODEX_HOME").map(Into::into).unwrap_or_else(|_| dirs::home_dir().unwrap_or_default().join(".codex"));
    let raw = std::fs::read(home.join("auth.json")).map_err(|_| FetchError::Auth("未找到 ~/.codex/auth.json，请登录 Codex".into()))?;
    let auth: Value = serde_json::from_slice(&raw)?;
    let t = &auth["tokens"];
    let token = t["access_token"].as_str().ok_or_else(|| FetchError::Auth("Codex 未使用 ChatGPT 登录".into()))?;
    if let Some(c) = t["id_token"].as_str().and_then(jwt_claims) {
        base.account = c["email"].as_str().map(str::to_string);
        base.plan = c["https://api.openai.com/auth"]["chatgpt_plan_type"].as_str().map(str::to_string);
    }
    base.source = Some("~/.codex/auth.json".into());
    let mut req = http.get("https://chatgpt.com/backend-api/wham/usage").bearer_auth(token).header("Accept", "application/json");
    if let Some(acc) = t["account_id"].as_str() {
        req = req.header("ChatGPT-Account-Id", acc);
    }
    let v = check(req.send().await?).await.map_err(|e| match e {
        FetchError::Auth(_) => FetchError::Auth("Codex 登录已过期，请打开 Codex 重新登录".into()),
        e => e,
    })?;
    Ok(parse(&v, base.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows() {
        let v: Value = serde_json::json!({
            "plan_type": "plus",
            "rate_limit": {
                "primary_window": {"used_percent": 3, "limit_window_seconds": 18000, "reset_at": 1793911892},
                "secondary_window": {"used_percent": 15, "limit_window_seconds": 604800, "reset_at": 1794439025}
            },
            "credits": {"has_credits": false, "balance": "0"}
        });
        let u = parse(&v, ProviderUsage::new("codex", "Codex"));
        assert_eq!(u.plan.as_deref(), Some("plus"));
        assert_eq!(u.windows.len(), 2);
        assert_eq!(u.windows[0].label, "5 小时");
        assert_eq!(u.windows[1].kind, WindowKind::Weekly);
        assert_eq!(u.windows[1].used_percent, Some(15.0));
        assert_eq!(u.windows[1].resets_at.unwrap().timestamp(), 1794439025);
    }
}
