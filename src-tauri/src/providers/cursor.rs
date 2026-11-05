use super::{check, finish, FResult, FetchError};
use crate::model::{num, parse_time, ProviderUsage, Unit, UsageWindow, WindowKind};
use crate::secrets::{chromium, jwt_claims, jwt_expired, vscdb};
use crate::settings::Settings;
use base64::Engine;
use serde_json::Value;

const ENC_PREFIX: &str = "cursor-safe-storage:v1:";

fn app_token() -> Option<String> {
    let raw = vscdb::read_item(&vscdb::global_state_db("Cursor"), "cursorAuth/accessToken")?;
    let token = match raw.strip_prefix(ENC_PREFIX) {
        Some(b64) => {
            let blob = base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()?;
            ["Cursor Key", "Cursor"].iter().find_map(|acc| {
                let key = chromium::safe_storage_key("Cursor Safe Storage", Some(acc))?;
                String::from_utf8(chromium::decrypt(&blob, &key, false)?).ok()
            })?
        }
        None => raw,
    };
    (!jwt_expired(&token)).then_some(token)
}

fn session_cookie(token: &str) -> Option<String> {
    let sub = jwt_claims(token)?["sub"].as_str()?.to_string();
    let uid = sub.rsplit('|').next()?.to_string();
    Some(format!("WorkosCursorSessionToken={uid}%3A%3A{token}"))
}

fn cents(v: &Value) -> Option<f64> {
    num(v).map(|c| c / 100.0)
}

pub fn parse(v: &Value, base: ProviderUsage) -> ProviderUsage {
    let mut u = base;
    let end = parse_time(&v["billingCycleEnd"]);
    if let Some(m) = v["membershipType"].as_str() {
        u.plan = Some(m.to_string());
    }
    let ind = &v["individualUsage"];
    let plan = &ind["plan"];
    if plan["enabled"].as_bool() != Some(false) && !plan.is_null() {
        if let Some(p) = num(&plan["totalPercentUsed"]) {
            u.windows.push(UsageWindow::percent("套餐总用量", WindowKind::BillingCycle, p, end));
        }
        if let Some(used) = cents(&plan["used"]) {
            let mut w = UsageWindow::amount("API 模型额度", WindowKind::BillingCycle, Unit::Usd, used, cents(&plan["limit"]), end);
            if let Some(p) = num(&plan["apiPercentUsed"]) {
                w.used_percent = Some(p.clamp(0.0, 100.0));
            }
            if let Some(b) = cents(&plan["breakdown"]["bonus"]).filter(|b| *b > 0.0) {
                w = w.with_note(format!("另有赠送 ${b:.2}"));
            }
            u.windows.push(w);
        }
        if let Some(p) = num(&plan["autoPercentUsed"]) {
            u.windows.push(UsageWindow::percent("Auto / Composer", WindowKind::BillingCycle, p, end));
        }
    }
    let od = &ind["onDemand"];
    if od["enabled"].as_bool() == Some(true) {
        if let Some(used) = cents(&od["used"]) {
            u.windows.push(UsageWindow::amount("按需用量", WindowKind::BillingCycle, Unit::Usd, used, cents(&od["limit"]), end));
        }
    }
    let team = &v["teamUsage"]["onDemand"];
    if team["enabled"].as_bool() == Some(true) {
        if let Some(used) = cents(&team["used"]) {
            u.windows.push(UsageWindow::amount("团队按需", WindowKind::BillingCycle, Unit::Usd, used, cents(&team["limit"]), end));
        }
    }
    u
}

/// Legacy request-based plans (`/api/usage`): `gpt-4` bucket = premium requests per cycle.
fn parse_legacy(v: &Value, base: ProviderUsage) -> ProviderUsage {
    let mut u = base;
    let start = parse_time(&v["startOfMonth"]);
    let end = start.map(|s| s + chrono::Months::new(1));
    if let Some(g) = v.get("gpt-4") {
        if let Some(used) = num(&g["numRequests"]) {
            u.windows.push(UsageWindow::amount("高级请求 (月)", WindowKind::BillingCycle, Unit::Requests, used, num(&g["maxRequestUsage"]), end));
        }
    }
    u
}

pub async fn fetch(http: &reqwest::Client, s: &Settings) -> ProviderUsage {
    let mut base = ProviderUsage::new("cursor", "Cursor");
    let db = vscdb::global_state_db("Cursor");
    base.account = vscdb::read_item(&db, "cursorAuth/cachedEmail");
    base.plan = vscdb::read_item(&db, "cursorAuth/stripeMembershipType");
    let r = run(http, s, &mut base).await;
    finish(base, r)
}

async fn run(http: &reqwest::Client, s: &Settings, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    let (cookie, source) = if let Some(t) = s.manual_token("cursor") {
        let c = if t.contains('=') { t } else { format!("WorkosCursorSessionToken={t}") };
        (c, "手动 Cookie".to_string())
    } else if let Some(c) = app_token().as_deref().and_then(session_cookie) {
        (c, "Cursor.app".to_string())
    } else {
        let (cookies, src) = chromium::find_cookies("cursor.com", Some("WorkosCursorSessionToken"))
            .ok_or_else(|| FetchError::Auth("未找到 Cursor 登录 (Cursor.app 或浏览器)".into()))?;
        (chromium::header(&cookies), src)
    };
    base.source = Some(source);
    let get = |path: &str| http.get(format!("https://cursor.com{path}")).header("Cookie", cookie.clone()).header("Origin", "https://cursor.com").header("Referer", "https://cursor.com/dashboard").send();
    if let Ok(me) = check(get("/api/auth/me").await?).await {
        if let Some(e) = me["email"].as_str() {
            base.account = Some(e.to_string());
        }
        if let Some(sub) = me["sub"].as_str() {
            let v = check(get(&format!("/api/usage?user={}", urlencoding::encode(sub))).await?).await.ok();
            let summary = check(get("/api/usage-summary").await?).await?;
            super::debug_dump("cursor.summary", &summary);
            let mut u = parse(&summary, base.clone());
            if u.windows.is_empty() {
                if let Some(v) = v {
                    u = parse_legacy(&v, base.clone());
                }
            }
            return Ok(u);
        }
    }
    let summary = check(get("/api/usage-summary").await?).await?;
    Ok(parse(&summary, base.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_summary() {
        let v = serde_json::json!({
            "billingCycleStart": "2026-10-23T10:48:37.000Z",
            "billingCycleEnd": "2026-11-23T10:48:37.000Z",
            "membershipType": "pro",
            "individualUsage": {
                "plan": {"enabled": true, "used": 1500, "limit": 2000, "remaining": 500, "autoPercentUsed": 10, "apiPercentUsed": 60, "totalPercentUsed": 75},
                "onDemand": {"enabled": true, "used": 250, "limit": 1000}
            }
        });
        let u = parse(&v, ProviderUsage::new("cursor", "Cursor"));
        assert_eq!(u.windows[0].used_percent, Some(75.0));
        assert_eq!(u.windows[1].used, Some(15.0));
        assert_eq!(u.windows[1].used_percent, Some(60.0));
        assert_eq!(u.windows.len(), 4);
        assert_eq!(u.windows[3].limit, Some(10.0));
        assert!(u.windows[0].resets_at.is_some());
    }
}
