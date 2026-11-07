use super::{check, debug_dump, finish, FResult, FetchError};
use crate::model::{num, parse_time, ProviderUsage, Unit, UsageWindow, WindowKind};
use crate::secrets::chromium;
use crate::settings::Settings;
use serde_json::Value;

const SITES: &[(&str, &str)] = &[("https://qoder.com", "qoder.com"), ("https://qoder.com.cn", "qoder.com.cn")];

/// Local account info written by the Qoder desktop app (no secrets inside).
fn local_status() -> Option<(String, bool)> {
    for dir in [".qoder-cn", ".qoder"] {
        let p = dirs::home_dir().unwrap_or_default().join(dir).join(".qoder-app-status.json");
        let Ok(b) = std::fs::read(&p) else { continue };
        let v: Value = serde_json::from_slice(&b).ok()?;
        if v["logged_in"].as_bool() != Some(true) {
            continue;
        }
        let account = v["name"].as_str().or(v["email"].as_str()).unwrap_or_default().to_string();
        let cn = v["product"].as_str().is_some_and(|p| p.contains("cn")) || dir == ".qoder-cn";
        return Some((account, cn));
    }
    None
}

fn quota(summary: &Value) -> Option<(f64, f64, f64)> {
    let used = num(&summary["usedValue"]).or(num(&summary["used_value"]))?;
    let total = num(&summary["limitValue"]).or(num(&summary["limit_value"]))?;
    let remaining = num(&summary["remainingValue"]).or(num(&summary["remaining_value"])).unwrap_or((total - used).max(0.0));
    (total > 0.0).then_some((used, total, remaining))
}

fn summary_of(v: &Value, key: &str) -> Option<(f64, f64, f64)> {
    let c = &v[key];
    let s = if c["quotaSummary"].is_object() { &c["quotaSummary"] } else { &c["quota_summary"] };
    quota(s)
}

/// Quota containers in the response. `plan_quota` resets each cycle (`nextResetAt`);
/// resource packs are one-shot and expire individually (`quota_detail[].expires_at`).
pub fn parse(v: &Value, mut base: ProviderUsage) -> FResult<ProviderUsage> {
    let resets = parse_time(&v["nextResetAt"]).or(parse_time(&v["next_reset_at"]));
    let mut found = false;
    if let Some((used, total, _)) = summary_of(v, "plan_quota").or(summary_of(v, "planQuota")) {
        base.windows.push(UsageWindow::amount("套餐额度", WindowKind::Monthly, Unit::Credits, used, Some(total), resets).with_note("周期重置"));
        found = true;
    }
    for key in ["resource_package_quota", "resourcePackageQuota", "dedicated_resource_package_quota", "dedicatedResourcePackageQuota"] {
        let Some((used, total, _)) = summary_of(v, key) else { continue };
        found = true;
        if total == 0.0 && used == 0.0 {
            continue;
        }
        let details = &v[key]["quota_detail"];
        let expiry = details.as_array().and_then(|a| {
            a.iter()
                .filter(|d| d["is_active"].as_bool().unwrap_or(true))
                .filter_map(|d| parse_time(&d["expires_at"]))
                .filter(|t| t.timestamp() > 0)
                .min()
        });
        let n = details.as_array().map(|a| a.len()).unwrap_or(0);
        let w = UsageWindow::amount("资源包", WindowKind::Pack, Unit::Credits, used, Some(total), expiry);
        base.windows.push(if n > 1 { w.with_note(format!("{n} 个包 · 最早到期")) } else { w.with_note("到期") });
    }
    if !found {
        // Fallback for the merged shape documented by CodexBar: totalQuota + sharedQuota.
        let mut used = 0.0;
        let mut total = 0.0;
        for key in ["totalQuota", "total_quota", "sharedQuota", "shared_quota"] {
            if let Some((u, t, _)) = summary_of(v, key) {
                used += u;
                total += t;
                found = true;
            }
        }
        if !found {
            return Err(FetchError::Other("响应中无额度数据".into()));
        }
        base.windows.push(UsageWindow::amount("大模型额度", WindowKind::Monthly, Unit::Credits, used, Some(total), resets).with_note("周期重置"));
    }
    Ok(base)
}

async fn query(http: &reqwest::Client, origin: &str, cookie: &str, base: ProviderUsage) -> FResult<ProviderUsage> {
    let resp = http
        .get(format!("{origin}/api/v2/me/usages/big_model_credits"))
        .header("Cookie", cookie)
        .header("Accept", "application/json, text/plain, */*")
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Origin", origin)
        .header("Referer", format!("{origin}/account/usage"))
        .header("X-Requested-With", "XMLHttpRequest")
        .header("Bx-V", "2.5.35")
        .send()
        .await?;
    let v = check(resp).await?;
    debug_dump("qoder", &v);
    if let Some(c) = v["code"].as_i64() {
        if c != 0 && c != 200 {
            return Err(if matches!(c, 401 | 403 | -401) { FetchError::Auth("Qoder 会话已失效".into()) } else { FetchError::Other(format!("Qoder 错误 {c}: {}", v["message"].as_str().or(v["msg"].as_str()).unwrap_or(""))) });
        }
    }
    let body = if v["data"].is_object() { &v["data"] } else { &v };
    parse(body, base)
}

async fn run(http: &reqwest::Client, s: &Settings, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    let (account, cn) = local_status().unwrap_or_else(|| (String::new(), false));
    if !account.is_empty() {
        base.account = Some(account);
    }
    let mut sites: Vec<(&str, &str)> = SITES.to_vec();
    if cn {
        sites.reverse();
    }
    if let Some(cookie) = s.manual_token("qoder") {
        let cookie = cookie.trim().trim_start_matches("Cookie:").trim().to_string();
        let mut last = FetchError::Auth("手动 Cookie 被拒绝".into());
        for (origin, _) in &sites {
            base.source = Some(format!("手动 Cookie ({origin})"));
            match query(http, origin, &cookie, base.clone()).await {
                Ok(u) => return Ok(u),
                Err(e) => last = e,
            }
        }
        return Err(last);
    }
    let mut last = FetchError::Auth("未找到 Qoder 浏览器会话：请在浏览器登录 qoder.com 或 qoder.com.cn，或在设置粘贴 Cookie".into());
    for (origin, domain) in sites {
        let Some((cookies, src)) = chromium::find_cookies(domain, None) else { continue };
        base.source = Some(format!("{src} ({domain})"));
        match query(http, origin, &chromium::header(&cookies), base.clone()).await {
            Ok(u) => return Ok(u),
            Err(e) => last = e,
        }
    }
    Err(last)
}

pub async fn fetch(http: &reqwest::Client, s: &Settings) -> ProviderUsage {
    let mut base = ProviderUsage::new("qoder", "Qoder");
    let r = run(http, s, &mut base).await;
    finish(base, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plan_and_packs() {
        let v = serde_json::json!({
            "plan_quota": {"quota_summary": {"used_value": 180.0, "limit_value": 300, "remaining_value": 120}},
            "resource_package_quota": {"quota_summary": {"used_value": 0, "limit_value": 100, "remaining_value": 100},
                "quota_detail": [{"is_active": true, "expires_at": 1796647204320u64}, {"is_active": true, "expires_at": 0}]},
            "dedicated_resource_package_quota": {"quota_summary": {"used_value": 0, "limit_value": 0, "remaining_value": 0}},
            "nextResetAt": 1795264766737u64
        });
        let u = parse(&v, ProviderUsage::new("qoder", "Qoder")).unwrap();
        assert_eq!(u.windows.len(), 2);
        assert_eq!((u.windows[0].used, u.windows[0].limit), (Some(180.0), Some(300.0)));
        assert_eq!(u.windows[0].kind, WindowKind::Monthly);
        let pack = &u.windows[1];
        assert_eq!((pack.used, pack.limit), (Some(0.0), Some(100.0)));
        assert_eq!(pack.resets_at, chrono::DateTime::from_timestamp_millis(1796647204320));
    }

    #[test]
    fn falls_back_to_total_quota() {
        let v = serde_json::json!({
            "totalQuota": {"quotaSummary": {"usedValue": 120.5, "limitValue": 2000}},
            "sharedQuota": {"quotaSummary": {"usedValue": 10, "limitValue": 500}},
            "nextResetAt": "2026-12-01T00:00:00Z"
        });
        let u = parse(&v, ProviderUsage::new("qoder", "Qoder")).unwrap();
        let w = &u.windows[0];
        assert_eq!((w.used, w.limit), (Some(130.5), Some(2500.0)));
        assert!(w.resets_at.is_some());
    }
}
