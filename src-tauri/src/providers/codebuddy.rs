use super::{check, debug_dump, finish, FResult, FetchError};
use crate::model::{num, parse_time, ProviderUsage, Unit, UsageWindow, WindowKind};
use crate::secrets::{chromium, jwt_claims, jwt_expired, vscode_secret, vscdb};
use crate::settings::Settings;
use serde_json::{json, Value};

const SITES: &[&str] = &["workbuddy.cn", "codebuddy.cn"];
const SECRET_KEY: &str = "Tencent-Cloud.coding-copilot.new.accessToken";
const HOST_APPS: &[&str] = &["CodeBuddy CN", "CodeBuddy", "Code", "Code - Insiders", "Cursor", "Trae CN", "Trae", "Kiro", "Qoder", "Devin", "Windsurf"];
const PACKAGE_CODES: &[&str] = &[
    "TCACA_code_008_cfWoLwvjU4",
    "TCACA_code_009_0XmEQc2xOf",
    "TCACA_code_038_OhvqZtiPKr",
    "TCACA_code_007_nzdH5h4Nl0",
    "TCACA_code_028_NtpWi0jzXs",
    "TCACA_code_029_6wCGEWquYy",
    "TCACA_code_030_BjSt89qTvr",
];

fn cycle_label(acc: &Value) -> (&'static str, WindowKind) {
    let (Some(s), Some(e)) = (parse_time(&acc["CycleStartTime"]), parse_time(&acc["CycleEndTime"])) else { return ("月度", WindowKind::Monthly) };
    match (e - s).num_hours() {
        h if h <= 36 => ("每日", WindowKind::Daily),
        h if h <= 240 => ("每周", WindowKind::Weekly),
        _ => ("月度", WindowKind::Monthly),
    }
}

fn pnum(acc: &Value, key: &str) -> Option<f64> {
    num(&acc[format!("{key}Precise")]).or(num(&acc[key]))
}

/// Accounts mix recurring packs (cycle resets before the pack expires) and one-shot bonus packs.
pub fn parse(v: &Value, base: ProviderUsage) -> ProviderUsage {
    let mut u = base;
    let data = if v["data"]["Response"]["Data"].is_object() { &v["data"]["Response"]["Data"] } else if v["Response"]["Data"].is_object() { &v["Response"]["Data"] } else { &v["data"] };
    let mut accounts = data["Accounts"].as_array().cloned().unwrap_or_default();
    accounts.sort_by_key(|a| parse_time(&a["CycleEndTime"]).map(|t| t.timestamp()).unwrap_or(i64::MAX));
    for acc in &accounts {
        let name = acc["PackageName"].as_str().or(acc["SubProductName"].as_str()).unwrap_or("资源包");
        let cycle_end = parse_time(&acc["CycleEndTime"]);
        let deduct_end = parse_time(&acc["DeductionEndTime"]).or(parse_time(&acc["ExpireTime"]));
        let recurring = matches!((cycle_end, deduct_end), (Some(c), Some(d)) if (d - c).num_hours() > 48);
        let cycle_size = pnum(acc, "CycleCapacitySize");
        let w = if recurring {
            let (label, kind) = cycle_label(acc);
            let used = pnum(acc, "CycleCapacityUsed").or_else(|| Some(cycle_size? - pnum(acc, "CycleCapacityRemain")?)).unwrap_or(0.0);
            UsageWindow::amount(&format!("{name} ({label})"), kind, Unit::Credits, used, cycle_size, cycle_end).with_note("周期重置")
        } else {
            let size = pnum(acc, "CapacitySize").or(cycle_size);
            let used = pnum(acc, "CapacityUsed").or_else(|| Some(size? - pnum(acc, "CapacityRemain")?)).unwrap_or(0.0);
            UsageWindow::amount(name, WindowKind::Pack, Unit::Credits, used, size, cycle_end.or(deduct_end)).with_note("到期")
        };
        if recurring && u.plan.is_none() {
            u.plan = Some(name.to_string());
        }
        // Same-named one-shot packs are merged; accounts are sorted, so the first one holds the earliest expiry.
        match u.windows.iter_mut().find(|x| x.kind == WindowKind::Pack && w.kind == WindowKind::Pack && x.label == w.label) {
            Some(x) => {
                x.used = Some(x.used.unwrap_or(0.0) + w.used.unwrap_or(0.0));
                x.limit = Some(x.limit.unwrap_or(0.0) + w.limit.unwrap_or(0.0));
                x.used_percent = x.limit.filter(|l| *l > 0.0).map(|l| (x.used.unwrap_or(0.0) / l * 100.0).clamp(0.0, 100.0));
                let n = x.note.as_deref().and_then(|n| n.split(' ').next()?.parse::<u32>().ok()).unwrap_or(1) + 1;
                x.note = Some(format!("{n} 个包 · 最早到期"));
            }
            None => u.windows.push(w),
        }
    }
    u.windows.sort_by_key(|w| w.kind == WindowKind::Pack);
    if u.plan.is_none() {
        u.plan = accounts.first().and_then(|a| a["PackageName"].as_str()).map(str::to_string);
    }
    u
}

fn ok_payload(v: &Value) -> FResult<()> {
    match v["code"].as_i64() {
        None | Some(0) => Ok(()),
        Some(401) => Err(FetchError::Auth("CodeBuddy 登录失效".into())),
        Some(c) => Err(FetchError::Other(format!("CodeBuddy 错误 {c}: {}", v["msg"].as_str().unwrap_or("")))),
    }
}

/// Token saved by the CodeBuddy VS Code extension / CodeBuddy IDE in SecretStorage.
fn ide_token() -> Option<(String, String)> {
    HOST_APPS.iter().find_map(|app| {
        let plain = vscode_secret(app, SECRET_KEY)?;
        let start = plain.find("\"accessToken\":\"")? + 15;
        let token = plain[start..].split('"').next()?.to_string();
        (!jwt_expired(&token)).then(|| (token, app.to_string()))
    })
}

fn chrome_ua() -> String {
    let ver = std::fs::read_to_string(vscdb::app_support("Google/Chrome/Last Version")).unwrap_or_default();
    let ver = ver.trim();
    if ver.is_empty() { super::BROWSER_UA.to_string() } else { format!("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{ver} Safari/537.36") }
}

pub async fn fetch(http: &reqwest::Client, s: &Settings) -> ProviderUsage {
    let mut base = ProviderUsage::new("codebuddy", "CodeBuddy");
    let r = run(http, s, &mut base).await;
    finish(base, r)
}

/// CodeBuddy and WorkBuddy share one Tencent account; a token for either works for both.
pub fn shared_token(s: &Settings) -> Option<(String, String)> {
    ["codebuddy", "workbuddy"]
        .iter()
        .find_map(|id| s.manual_token(id))
        .map(|t| (t.trim_start_matches("Bearer ").to_string(), "手动 Token".to_string()))
        .or_else(ide_token)
}

pub fn account_from_token(token: &str) -> Option<String> {
    let c = jwt_claims(token)?;
    c["nickname"].as_str().or(c["preferred_username"].as_str()).map(str::to_string)
}

/// `packages = false` lists every package on the account (WorkBuddy view) instead of only CodeBuddy packs.
pub async fn query(http: &reqwest::Client, site: &str, auth: (&str, &str), packages: bool, base: ProviderUsage) -> FResult<ProviderUsage> {
    let origin = format!("https://www.{site}");
    let mut body = json!({"PageNumber": 1, "PageSize": 200, "ProductCode": "p_tcaca", "Status": [0, 3], "OnlyValidPeriod": true, "NeedInUsage": true});
    if packages {
        body["PackageCodes"] = json!(PACKAGE_CODES);
    }
    let resp = http
        .post(format!("{origin}/billing/meter/get-user-resource"))
        .header(auth.0, auth.1)
        .header("User-Agent", chrome_ua())
        .header("Origin", &origin)
        .header("Referer", format!("{origin}/profile/plans-usage"))
        .header("x-client-platform", "web")
        .header("Accept", "application/json, text/plain, */*")
        .json(&body)
        .send()
        .await?;
    let v = check(resp).await?;
    debug_dump("codebuddy", &v);
    ok_payload(&v)?;
    Ok(parse(&v, base))
}

async fn run(http: &reqwest::Client, s: &Settings, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    if let Some((token, src)) = shared_token(s) {
        base.source = Some(src);
        base.account = account_from_token(&token);
        let bearer = format!("Bearer {token}");
        return query(http, SITES[0], ("Authorization", &bearer), true, base.clone()).await;
    }
    let mut last = FetchError::Auth("未找到 CodeBuddy 登录：请在 VS Code/CodeBuddy IDE 登录 CodeBuddy 插件、浏览器登录 workbuddy.cn，或在设置粘贴 Access Token".into());
    for site in SITES {
        let Some((cookies, src)) = chromium::find_cookies(site, None) else { continue };
        base.source = Some(format!("{src} ({site})"));
        match query(http, site, ("Cookie", &chromium::header(&cookies)), true, base.clone()).await {
            Ok(u) => return Ok(u),
            Err(FetchError::Auth(_)) => last = FetchError::Auth(format!("{site} 浏览器会话不被接口接受；请在 VS Code 登录 CodeBuddy 插件，或在设置粘贴 Access Token（官网 套餐与用量 页请求头 Authorization）")),
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_accounts() {
        let v = serde_json::json!({"code": 0, "data": {"Response": {"Data": {"Accounts": [
            {"PackageName": "基础体验包", "CycleStartTime": "2026-11-01 00:00:00", "CycleEndTime": "2026-12-01 00:00:00", "DeductionEndTime": "2027-11-01 00:00:00", "CycleCapacityRemainPrecise": "493.46", "CycleCapacitySizePrecise": "500"},
            {"PackageName": "活动赠送包", "CycleStartTime": "2026-11-01 00:00:00", "CycleEndTime": "2026-11-15 00:00:00", "DeductionEndTime": "2026-11-15 00:00:00", "CapacityUsed": 10, "CapacitySize": 100},
            {"PackageName": "活动赠送包", "CycleStartTime": "2026-11-01 00:00:00", "CycleEndTime": "2026-11-20 00:00:00", "DeductionEndTime": "2026-11-20 00:00:00", "CapacityUsed": 5, "CapacitySize": 50}
        ]}}}});
        let u = parse(&v, ProviderUsage::new("codebuddy", "CodeBuddy"));
        assert_eq!(u.plan.as_deref(), Some("基础体验包"));
        assert_eq!(u.windows.len(), 2);
        assert!((u.windows[0].used.unwrap() - 6.54).abs() < 1e-9);
        assert_eq!(u.windows[0].kind, WindowKind::Monthly);
        let pack = &u.windows[1];
        assert_eq!((pack.used, pack.limit), (Some(15.0), Some(150.0)));
        assert_eq!(pack.note.as_deref(), Some("2 个包 · 最早到期"));
        assert_eq!(pack.resets_at, parse_time(&serde_json::json!("2026-11-15 00:00:00")));
    }
}
