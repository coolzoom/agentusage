use super::{check, finish, FResult, FetchError};
use crate::model::{num, ts, ProviderUsage, Status, Unit, UsageWindow, WindowKind};
use crate::secrets::vscdb;
use base64::Engine;
use serde_json::{json, Value};

const APPS: &[&str] = &["Devin", "Windsurf"];

struct Auth {
    api_key: String,
    server: String,
    cached_proto: Option<String>,
    app: &'static str,
}

fn load_auth() -> Option<Auth> {
    APPS.iter().find_map(|app| {
        let raw = vscdb::read_item(&vscdb::global_state_db(app), "windsurfAuthStatus")?;
        let v: Value = serde_json::from_str(&raw).ok()?;
        Some(Auth {
            api_key: v["apiKey"].as_str()?.to_string(),
            server: v["apiServerUrl"].as_str().unwrap_or("https://server.codeium.com").trim_end_matches('/').to_string(),
            cached_proto: v["userStatusProtoBinaryBase64"].as_str().map(str::to_string),
            app,
        })
    })
}

fn cycle_from_plan_info(app: &str) -> (Option<i64>, Option<i64>, Option<String>) {
    let Some(c) = vscdb::open_readonly(&vscdb::global_state_db(app)) else { return (None, None, None) };
    let v: Option<String> = c.query_row("select value from ItemTable where key like 'windsurf.reactSettings.cachedPlanInfoData%' limit 1", [], |r| r.get(0)).ok();
    let Some(v) = v.and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return (None, None, None) };
    (v["startTimestamp"].as_i64().map(|x| x / 1000), v["endTimestamp"].as_i64().map(|x| x / 1000), v["billingStrategy"].as_str().map(str::to_string))
}

pub fn parse_status(us: &Value, base: ProviderUsage) -> ProviderUsage {
    let mut u = base;
    let ps = &us["planStatus"];
    u.account = us["email"].as_str().map(str::to_string).or(u.account);
    u.plan = ps["planInfo"]["planName"].as_str().map(str::to_string).or(u.plan);
    if let Some(d) = num(&ps["dailyQuotaRemainingPercent"]) {
        u.windows.push(UsageWindow::percent("每日额度", WindowKind::Daily, 100.0 - d, num(&ps["dailyQuotaResetAtUnix"]).and_then(|x| ts(x as i64))));
    }
    if let Some(w) = num(&ps["weeklyQuotaRemainingPercent"]) {
        u.windows.push(UsageWindow::percent("每周额度", WindowKind::Weekly, 100.0 - w, num(&ps["weeklyQuotaResetAtUnix"]).and_then(|x| ts(x as i64))));
    }
    let limit = num(&ps["availablePromptCredits"]).filter(|x| *x > 0.0);
    if let (Some(l), Some(used)) = (limit, num(&ps["usedPromptCredits"])) {
        u.windows.push(UsageWindow::amount("Prompt Credits", WindowKind::BillingCycle, Unit::Credits, used / 100.0, Some(l / 100.0), parse_ts_obj(&ps["planEnd"])));
    }
    if let Some(m) = num(&ps["overageBalanceMicros"]).filter(|m| *m < 0.0) {
        u.windows.push(UsageWindow::amount("超额用量", WindowKind::BillingCycle, Unit::Usd, -m / 1e6, None, None).with_note("超出套餐部分"));
    }
    u
}

fn parse_ts_obj(v: &Value) -> Option<chrono::DateTime<chrono::Utc>> {
    match v {
        Value::String(_) => crate::model::parse_time(v),
        Value::Object(_) => num(&v["seconds"]).and_then(|s| ts(s as i64)),
        _ => None,
    }
}

/// Offline fallback: decodes the PlanStatus fields we know from the cached proto.
/// UserStatus.13 = PlanStatus { 14 daily remaining %, 15 weekly remaining %, 16 overage micros, 17/18 reset unix }.
pub fn parse_cached_proto(b64: &str, base: ProviderUsage) -> Option<ProviderUsage> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let plan = fields(&bytes).into_iter().find(|(f, _)| *f == 13).and_then(|(_, v)| match v {
        Field::Bytes(b) => Some(b),
        _ => None,
    })?;
    let mut ps = serde_json::Map::new();
    for (f, v) in fields(plan) {
        if let Field::Varint(x) = v {
            let key = match f {
                14 => "dailyQuotaRemainingPercent",
                15 => "weeklyQuotaRemainingPercent",
                16 => "overageBalanceMicros",
                17 => "dailyQuotaResetAtUnix",
                18 => "weeklyQuotaResetAtUnix",
                _ => continue,
            };
            ps.insert(key.into(), json!(x as i64));
        }
    }
    Some(parse_status(&json!({ "planStatus": ps }), base))
}

enum Field<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Other,
}

fn fields(b: &[u8]) -> Vec<(u32, Field<'_>)> {
    fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
        let (mut r, mut s) = (0u64, 0);
        loop {
            let x = *b.get(*i)?;
            *i += 1;
            r |= ((x & 0x7f) as u64) << s;
            s += 7;
            if x < 0x80 || s >= 64 {
                return Some(r);
            }
        }
    }
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let Some(k) = varint(b, &mut i) else { break };
        let (f, t) = ((k >> 3) as u32, k & 7);
        let v = match t {
            0 => match varint(b, &mut i) { Some(x) => Field::Varint(x), None => break },
            2 => {
                let Some(l) = varint(b, &mut i) else { break };
                let end = i + l as usize;
                if end > b.len() {
                    break;
                }
                let s = &b[i..end];
                i = end;
                Field::Bytes(s)
            }
            1 => { i += 8; Field::Other }
            5 => { i += 4; Field::Other }
            _ => break,
        };
        out.push((f, v));
    }
    out
}

pub async fn fetch(http: &reqwest::Client) -> ProviderUsage {
    let mut base = ProviderUsage::new("devin", "Devin");
    let r = run(http, &mut base).await;
    finish(base, r)
}

async fn run(http: &reqwest::Client, base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    let auth = load_auth().ok_or_else(|| FetchError::Auth("未找到 Devin/Windsurf 登录信息".into()))?;
    base.source = Some(format!("{} app", auth.app));
    let (_, end, strategy) = cycle_from_plan_info(auth.app);
    let body = json!({"metadata": {"ideName": "windsurf", "ideVersion": "1.12.0", "extensionVersion": "1.12.0", "apiKey": auth.api_key, "locale": "zh-CN"}});
    let res = async {
        let resp = http
            .post(format!("{}/exa.seat_management_pb.SeatManagementService/GetUserStatus", auth.server))
            .header("Connect-Protocol-Version", "1")
            .json(&body)
            .send()
            .await?;
        check(resp).await
    }
    .await;
    let mut u = match res {
        Ok(v) => parse_status(&v["userStatus"], base.clone()),
        Err(FetchError::Other(e)) => match auth.cached_proto.as_deref().and_then(|p| parse_cached_proto(p, base.clone())) {
            Some(u) => u.status(Status::Stale(format!("离线缓存: {e}"))),
            None => return Err(FetchError::Other(e)),
        },
        Err(e) => return Err(e),
    };
    if let (Some(end), Some("quota")) = (end, strategy.as_deref()) {
        if let Some(w) = u.windows.iter_mut().find(|w| w.label == "超额用量") {
            w.resets_at = ts(end);
        }
    }
    Ok(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quota_status() {
        let v = json!({"email": "a@b.c", "planStatus": {"planInfo": {"planName": "Max"}, "dailyQuotaRemainingPercent": 100, "weeklyQuotaRemainingPercent": 82, "overageBalanceMicros": "-1760557", "dailyQuotaResetAtUnix": "1793952000", "weeklyQuotaResetAtUnix": "1794124800"}});
        let u = parse_status(&v, ProviderUsage::new("devin", "Devin"));
        assert_eq!(u.plan.as_deref(), Some("Max"));
        assert_eq!(u.windows[0].used_percent, Some(0.0));
        assert_eq!(u.windows[1].used_percent, Some(18.0));
        assert_eq!(u.windows[1].resets_at.unwrap().timestamp(), 1794124800);
        assert!((u.windows[2].used.unwrap() - 1.760557).abs() < 1e-9);
    }

    #[test]
    fn decodes_cached_proto() {
        // UserStatus { 13: PlanStatus { 14: 100, 15: 87, 17: 1793952000 } }
        let mut plan = vec![0x70, 100, 0x78, 87, 0x88, 0x01];
        let mut x = 1793952000u64;
        while x >= 0x80 { plan.push((x as u8) | 0x80); x >>= 7; }
        plan.push(x as u8);
        let mut msg = vec![0x6a, plan.len() as u8];
        msg.extend(plan);
        let b64 = base64::engine::general_purpose::STANDARD.encode(msg);
        let u = parse_cached_proto(&b64, ProviderUsage::new("devin", "Devin")).unwrap();
        assert_eq!(u.windows[1].used_percent, Some(13.0));
        assert_eq!(u.windows[0].resets_at.unwrap().timestamp(), 1793952000);
    }
}
