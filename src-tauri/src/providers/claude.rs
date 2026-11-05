use super::{check, finish, FResult, FetchError};
use crate::model::{num, parse_time, ProviderUsage, Unit, UsageWindow, WindowKind};
use crate::secrets::{chromium, keychain};
use crate::settings::Settings;
use serde_json::Value;

const WINDOWS: &[(&str, &str, WindowKind)] = &[
    ("five_hour", "5 小时", WindowKind::Session),
    ("seven_day", "每周 (全部模型)", WindowKind::Weekly),
    ("seven_day_opus", "每周 Opus", WindowKind::Weekly),
    ("seven_day_sonnet", "每周 Sonnet", WindowKind::Weekly),
    ("seven_day_oauth_apps", "每周 OAuth 应用", WindowKind::Weekly),
];

pub fn parse(v: &Value, base: ProviderUsage) -> ProviderUsage {
    let mut u = base;
    for (key, label, kind) in WINDOWS {
        let w = &v[*key];
        if let Some(p) = num(&w["utilization"]) {
            u.windows.push(UsageWindow::percent(label, *kind, p, parse_time(&w["resets_at"])));
        }
    }
    let e = &v["extra_usage"];
    if e["is_enabled"].as_bool() == Some(true) {
        if let Some(used) = num(&e["used_credits"]) {
            let limit = num(&e["monthly_limit"]).map(|l| l / 100.0);
            u.windows.push(UsageWindow::amount("额外用量 (月)", WindowKind::Monthly, Unit::Usd, used / 100.0, limit, None));
        }
    }
    for l in v["limits"].as_array().into_iter().flatten() {
        if let Some(p) = num(&l["utilization"]) {
            let label = l["display_name"].as_str().or(l["name"].as_str()).or(l["type"].as_str()).unwrap_or("限额");
            let secs = num(&l["window_seconds"]).unwrap_or(0.0) as i64;
            let kind = if secs > 0 { super::codex::window_label(secs).1 } else { WindowKind::Session };
            u.windows.push(UsageWindow::percent(label, kind, p, parse_time(&l["resets_at"])));
        }
    }
    if u.windows.is_empty() && u.plan.is_none() {
        u.plan = Some("Free".into());
    }
    u
}

fn oauth_token() -> Option<(String, Option<String>)> {
    let raw = keychain::read_string("Claude Code-credentials", None)
        .or_else(|| std::fs::read_to_string(dirs::home_dir()?.join(".claude/.credentials.json")).ok())?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    let o = &v["claudeAiOauth"];
    let exp = o["expiresAt"].as_i64().unwrap_or(i64::MAX);
    if exp < chrono::Utc::now().timestamp_millis() {
        return None;
    }
    Some((o["accessToken"].as_str()?.to_string(), o["subscriptionType"].as_str().map(str::to_string)))
}

pub async fn fetch(http: &reqwest::Client, s: &Settings) -> ProviderUsage {
    let mut base = ProviderUsage::new("claude", "Claude");
    let r = run(http, s, &mut base).await;
    finish(base, r)
}

async fn run(http: &reqwest::Client, s: &Settings, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    if let Some((token, plan)) = oauth_token() {
        base.plan = plan;
        base.source = Some("Claude Code OAuth".into());
        let resp = http
            .get("https://api.anthropic.com/api/oauth/usage")
            .bearer_auth(token)
            .header("anthropic-beta", "oauth-2025-04-20")
            .header("User-Agent", "claude-code/2.0.0")
            .send()
            .await?;
        match check(resp).await {
            Ok(v) => return Ok(parse(&v, base.clone())),
            Err(FetchError::Auth(_)) => {}
            Err(e) => return Err(e),
        }
    }
    let (cookie, source) = match s.manual_token("claude") {
        Some(t) if t.contains('=') => (t, "手动 Cookie".to_string()),
        Some(t) => (format!("sessionKey={t}"), "手动 sessionKey".to_string()),
        None => {
            let (cookies, src) = chromium::find_cookies("claude.ai", Some("sessionKey"))
                .or_else(|| claude_app_cookies().map(|c| (c, "Claude.app".to_string())))
                .ok_or_else(|| FetchError::Auth("未登录：Claude Code 无官方订阅凭据，浏览器/Claude.app 无 claude.ai 会话".into()))?;
            (chromium::header(&cookies), src)
        }
    };
    base.source = Some(source);
    let get = |url: String| http.get(url).header("Cookie", cookie.clone()).header("Accept", "application/json").header("Referer", "https://claude.ai/").send();
    let orgs = check(get("https://claude.ai/api/organizations".into()).await?).await?;
    let orgs = orgs.as_array().cloned().unwrap_or_default();
    let org = orgs
        .iter()
        .find(|o| o["capabilities"].as_array().is_some_and(|c| c.iter().any(|x| x == "chat")))
        .or(orgs.first())
        .ok_or_else(|| FetchError::Other("未找到 claude.ai 组织".into()))?;
    let id = org["uuid"].as_str().unwrap_or_default();
    base.account = org["name"].as_str().map(str::to_string);
    if base.plan.is_none() {
        base.plan = org["capabilities"].as_array().and_then(|c| c.iter().filter_map(|x| x.as_str()).find(|x| x.starts_with("claude_")).map(str::to_string));
    }
    let v = check(get(format!("https://claude.ai/api/organizations/{id}/usage")).await?).await?;
    super::debug_dump("claude.usage", &v);
    Ok(parse(&v, base.clone()))
}

fn claude_app_cookies() -> Option<Vec<chromium::Cookie>> {
    let db = crate::secrets::vscdb::app_support("Claude").join("Cookies");
    let c = chromium::read_cookies(&db, "Claude Safe Storage", None, "claude.ai");
    chromium::get(&c, "sessionKey").is_some().then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usage() {
        let v = serde_json::json!({
            "five_hour": {"utilization": 42.0, "resets_at": "2026-11-05T20:00:00+00:00"},
            "seven_day": {"utilization": 10, "resets_at": "2026-11-10T00:00:00Z"},
            "seven_day_opus": null,
            "extra_usage": {"is_enabled": true, "monthly_limit": 5000, "used_credits": 1234}
        });
        let u = parse(&v, ProviderUsage::new("claude", "Claude"));
        assert_eq!(u.windows.len(), 3);
        assert_eq!(u.windows[0].used_percent, Some(42.0));
        assert_eq!(u.windows[2].limit, Some(50.0));
    }
}
