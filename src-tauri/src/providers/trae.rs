use super::{check, debug_dump, finish, FResult, FetchError};
use crate::model::{num, parse_time, ProviderUsage, Status, Unit, UsageWindow, WindowKind};
use crate::secrets::{chromium, vscdb};
use crate::settings::Settings;
use serde_json::{json, Value};

struct Region {
    id: &'static str,
    cookie_domain: &'static str,
    hosts: &'static [&'static str],
    app: &'static str,
}

const REGIONS: &[Region] = &[
    Region { id: "cn", cookie_domain: "trae.cn", hosts: &["https://api.trae.cn"], app: "Trae CN" },
    Region { id: "global", cookie_domain: "trae.ai", hosts: &["https://api-sg-central.trae.ai", "https://api-us-east.trae.ai"], app: "Trae" },
];

fn local_plan(app: &str) -> Option<String> {
    let raw = std::fs::read(vscdb::app_support(app).join("User/globalStorage/storage.json")).ok()?;
    let v: Value = serde_json::from_slice(&raw).ok()?;
    let s: Value = serde_json::from_str(v["iCubeServerData://icube.cloudide"].as_str()?).ok()?;
    s["entitlementInfo"]["identityStr"].as_str().map(str::to_string)
}

fn pack_name(p: &Value) -> String {
    let b = &p["entitlement_base_info"];
    p["display_desc"].as_str().or(b["product_name"].as_str()).or(p["product_name"].as_str()).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| {
        match b["product_type"].as_i64().or(p["product_type"].as_i64()) {
            Some(0) => "免费".into(),
            Some(1) => "Pro".into(),
            Some(5) => "Pro+ Pack".into(),
            Some(t) => format!("套餐 {t}"),
            None => "套餐".into(),
        }
    })
}

/// Sums whatever usage/limit pairs a pack exposes. Credit billing uses `*_amount`;
/// older request billing uses `*_request_*` counters.
fn pack_usage(p: &Value) -> Option<(f64, f64, Unit)> {
    let usage = &p["usage"];
    let quota = &p["entitlement_base_info"]["quota"];
    if let (Some(used), Some(total)) = (num(&usage["consumed_amount"]).or(num(&usage["used_amount"])), num(&usage["total_amount"]).or(num(&quota["total_amount"]))) {
        return Some((used, total, Unit::Credits));
    }
    if let Some(total) = num(&quota["credits_limit"]).or(num(&quota["basic_usage_limit"])) {
        let used = num(&usage["credits_amount"]).or(num(&usage["credits_usage"])).or(num(&usage["basic_usage_amount"])).unwrap_or(0.0);
        return Some((used, total, Unit::Credits));
    }
    if let Some(total) = num(&quota["premium_model_fast_request_limit"]).filter(|t| *t > 0.0) {
        let used = num(&usage["premium_model_fast_amount"]).unwrap_or(0.0);
        return Some((used, total, Unit::Requests));
    }
    None
}

pub fn parse(v: &Value, base: ProviderUsage) -> ProviderUsage {
    let mut u = base;
    let root = if v["Result"].is_object() { &v["Result"] } else { v };
    let packs = root["user_entitlement_pack_list"].as_array().or(root["entitlement_list"].as_array()).cloned().unwrap_or_default();
    for p in &packs {
        let b = &p["entitlement_base_info"];
        let end = parse_time(&b["end_time"]).or(parse_time(&p["end_time"]));
        let name = pack_name(p);
        let extra = &b["product_extra"];
        let is_subscription = extra["subscription_extra"].is_object() || matches!(b["product_type"].as_i64(), Some(0) | Some(1));
        if is_subscription && (u.plan.is_none() || b["product_type"].as_i64().unwrap_or(0) > 0) {
            u.plan = Some(name.clone());
        }
        if let Some((used, total, unit)) = pack_usage(p) {
            if total > 0.0 || used > 0.0 {
                let monthly = is_subscription || extra["package_extra"]["package_duration_type"].as_i64() == Some(1);
                let (kind, note) = if monthly { (WindowKind::Monthly, "每月重置") } else { (WindowKind::Pack, "到期") };
                let label = p["group_name"].as_str().filter(|g| !g.is_empty() && !monthly).map(|g| format!("{name} · {g}")).unwrap_or(name);
                u.windows.push(UsageWindow::amount(&label, kind, unit, used, Some(total), end).with_note(note));
            }
        }
    }
    let s = &root["usage_summary"];
    if let (Some(c), Some(t)) = (num(&s["consumed_amount"]), num(&s["total_amount"])) {
        if packs.len() != 1 || u.windows.is_empty() {
            u.windows.insert(0, UsageWindow::amount("总 Credits", WindowKind::Balance, Unit::Credits, c, Some(t), None));
        }
    }
    u
}

pub async fn fetch(http: &reqwest::Client, s: &Settings) -> ProviderUsage {
    let mut base = ProviderUsage::new("trae", "Trae");
    let r = run(http, s, &mut base).await;
    finish(base, r)
}

async fn run(http: &reqwest::Client, s: &Settings, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    let regions: Vec<&Region> = REGIONS.iter().filter(|r| s.trae_region == "auto" || s.trae_region == r.id).collect();
    base.plan = regions.iter().find_map(|r| local_plan(r.app));
    if let Some(t) = s.manual_token("trae") {
        let token = t.trim_start_matches("Cloud-IDE-JWT ").to_string();
        base.source = Some("手动 Token".into());
        let mut last = None;
        for host in regions.iter().flat_map(|r| r.hosts.iter()) {
            match entitlements(http, host, &token, base.clone()).await {
                Ok(u) => return Ok(u),
                Err(e) => last = Some(e),
            }
        }
        return Err(last.unwrap_or_else(|| FetchError::Auth("Token 无效".into())));
    }
    for r in &regions {
        let Some((cookies, src)) = chromium::find_cookies(r.cookie_domain, None) else { continue };
        base.source = Some(format!("{src} ({})", r.cookie_domain));
        for host in r.hosts {
            let resp = http
                .post(format!("{host}/cloudide/api/v3/common/GetUserToken"))
                .header("Cookie", chromium::header(&cookies))
                .header("Origin", format!("https://www.{}", r.cookie_domain))
                .header("Referer", format!("https://www.{}/", r.cookie_domain))
                .json(&json!({}))
                .send()
                .await?;
            let Ok(v) = check(resp).await else { continue };
            debug_dump("trae.token", &v);
            let res = &v["Result"];
            let Some(token) = res["Token"].as_str().or(res["token"].as_str()).or(v["token"].as_str()) else { continue };
            base.account = res["UserID"].as_str().or(res["user_id"].as_str()).map(|s| format!("uid {s}"));
            return entitlements(http, host, token, base.clone()).await;
        }
    }
    let msg = "请在浏览器登录 trae.cn / trae.ai（本地 Trae token 已加密无法读取），或在设置中粘贴 Cloud-IDE-JWT";
    if base.plan.is_some() {
        base.source = Some("Trae 本地缓存".into());
        return Ok(base.clone().status(Status::Stale(msg.into())));
    }
    Err(FetchError::Auth(msg.into()))
}

async fn entitlements(http: &reqwest::Client, host: &str, token: &str, base: ProviderUsage) -> FResult<ProviderUsage> {
    let resp = http
        .post(format!("{host}/trae/api/v2/pay/user_current_entitlement_list"))
        .header("Authorization", format!("Cloud-IDE-JWT {token}"))
        .json(&json!({"require_usage": true, "full_data": true}))
        .send()
        .await?;
    let v = check(resp).await?;
    debug_dump("trae.entitlements", &v);
    Ok(parse(&v, base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_packs() {
        let v = json!({
            "user_entitlement_pack_list": [
                {"display_desc": "免费", "entitlement_base_info": {"product_type": 0, "end_time": 1795402117, "quota": {"total_amount": 300}}, "usage": {"consumed_amount": 120}},
                {"display_desc": "Pro", "entitlement_base_info": {"product_type": 1, "end_time": 1795402117}, "usage": {"consumed_amount": 50, "total_amount": 600}}
            ],
            "usage_summary": {"consumed_amount": 170, "total_amount": 900}
        });
        let u = parse(&v, ProviderUsage::new("trae", "Trae"));
        assert_eq!(u.plan.as_deref(), Some("Pro"));
        assert_eq!(u.windows.len(), 3);
        assert_eq!(u.windows[0].limit, Some(900.0));
        assert_eq!(u.windows[1].used, Some(120.0));
    }
}
