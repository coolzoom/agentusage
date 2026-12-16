use super::{debug_dump, finish, FResult, FetchError};
use crate::model::{num, parse_time, ProviderUsage, UsageWindow, WindowKind};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn short_group(name: &str) -> String {
    let t = name.trim();
    let lower = t.to_lowercase();
    if lower.contains("gemini") {
        return "Gemini".into();
    }
    if lower.contains("claude") && lower.contains("gpt") {
        return "Claude / GPT".into();
    }
    for suffix in [" Models", " models"] {
        if let Some(stripped) = t.strip_suffix(suffix) {
            return stripped.trim().to_string();
        }
    }
    t.to_string()
}

fn bucket_window(b: &Value) -> (&'static str, WindowKind, u8) {
    let w = b["window"]
        .as_str()
        .or(b["id"].as_str())
        .or(b["name"].as_str())
        .unwrap_or_default()
        .to_lowercase();
    if w.contains("5h") || w.contains("5-hour") || w.contains("five") {
        ("5 小时", WindowKind::Session, 0)
    } else if w.contains("day") || w.contains("daily") || w.contains("24h") {
        ("每日", WindowKind::Daily, 1)
    } else if w.contains("week") || w.contains("7d") {
        ("每周", WindowKind::Weekly, 2)
    } else if w.contains("month") || w.contains("30d") {
        ("每月", WindowKind::Monthly, 3)
    } else {
        ("额度", WindowKind::Session, 4)
    }
}

fn used_percent(b: &Value) -> Option<f64> {
    if let Some(rem) = num(&b["remaining_fraction"]).or_else(|| num(&b["remainingFraction"])) {
        return Some(((1.0 - rem) * 100.0).clamp(0.0, 100.0));
    }
    if let Some(used) = num(&b["used_fraction"]).or_else(|| num(&b["usedFraction"])) {
        return Some((used * 100.0).clamp(0.0, 100.0));
    }
    if let Some(rem_pct) = num(&b["remaining_percent"]).or_else(|| num(&b["remainingPercent"])) {
        return Some((100.0 - rem_pct).clamp(0.0, 100.0));
    }
    num(&b["used_percent"]).or_else(|| num(&b["usedPercent"])).map(|p| p.clamp(0.0, 100.0))
}

/// Parses `agy usage --json` output into normalized usage windows.
/// Disabled buckets (e.g. 5h window bypassed while weekly limit is exhausted) are omitted.
pub fn parse(v: &Value, mut base: ProviderUsage) -> FResult<ProviderUsage> {
    if let Some(status) = v["status"].as_str() {
        if !status.eq_ignore_ascii_case("success") && !status.eq_ignore_ascii_case("ok") {
            let msg = v["error"]
                .as_str()
                .or(v["message"].as_str())
                .or(v["response"].as_str())
                .unwrap_or("agy usage 查询失败");
            return Err(classify_error(msg));
        }
    }
    let data = if v["command"]["data"].is_object() {
        &v["command"]["data"]
    } else if v["data"].is_object() {
        &v["data"]
    } else {
        v
    };
    let groups = data["groups"]
        .as_array()
        .ok_or_else(|| FetchError::Other("响应中缺少 groups 字段".into()))?;

    for g in groups {
        let gname = g["name"]
            .as_str()
            .or(g["id"].as_str())
            .map(short_group)
            .unwrap_or_default();
        let mut items: Vec<(u8, UsageWindow)> = vec![];
        for b in g["buckets"].as_array().into_iter().flatten() {
            if b["disabled"].as_bool() == Some(true) {
                continue;
            }
            let Some(pct) = used_percent(b) else { continue };
            let (win_label, kind, rank) = bucket_window(b);
            let label = if gname.is_empty() {
                win_label.to_string()
            } else {
                format!("{gname} {win_label}")
            };
            // Unused 100% windows may emit epoch-zero stub timestamps; drop those.
            let reset = parse_time(&b["reset_time"])
                .or_else(|| parse_time(&b["resetTime"]))
                .or_else(|| parse_time(&b["resets_at"]))
                .filter(|t| t.timestamp() > 0);
            items.push((rank, UsageWindow::percent(&label, kind, pct, reset)));
        }
        items.sort_by_key(|(rank, _)| *rank);
        base.windows.extend(items.into_iter().map(|(_, w)| w));
    }
    Ok(base)
}

fn classify_error(msg: &str) -> FetchError {
    let lower = msg.to_lowercase();
    if [
        "not logged in",
        "not authenticated",
        "unauthenticated",
        "unauthorized",
        "sign in",
        "login",
        "api key",
        "401",
        "403",
    ]
    .iter()
    .any(|m| lower.contains(m))
    {
        FetchError::Auth(format!("Antigravity 未登录或凭据失效：{msg}"))
    } else {
        FetchError::Other(msg.to_string())
    }
}

/// Candidate `agy` CLI paths in priority order (newest user-managed CLI before older app helpers).
fn agy_candidates() -> Vec<PathBuf> {
    let mut raw: Vec<PathBuf> = vec![];
    if let Some(h) = dirs::home_dir() {
        raw.push(h.join(".gemini/bin/agy"));
        raw.push(h.join(".local/bin/agy"));
    }
    if let Ok(out) = Command::new("/usr/bin/which").arg("agy").output() {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                raw.push(PathBuf::from(p));
            }
        }
    }
    for p in [
        "/opt/homebrew/bin/agy",
        "/usr/local/bin/agy",
        "/Applications/Antigravity.app/Contents/Resources/bin/agy",
        "/Applications/Antigravity.app/Contents/Helpers/agy",
        "/Applications/Antigravity IDE.app/Contents/Resources/app/bin/agy",
        "/Applications/Gemini.app/Contents/Helpers/agy",
    ] {
        raw.push(PathBuf::from(p));
    }
    let mut seen = HashSet::new();
    raw.into_iter()
        .filter(|p| p.is_file())
        .filter(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())))
        .collect()
}

fn run_usage_cmd(bin: &Path, secs: u64) -> Result<(bool, String, String), String> {
    let mut child = Command::new(bin)
        .args(["usage", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 {} 失败: {e}", bin.display()))?;
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child.wait_with_output().map_err(|e| e.to_string())?;
                return Ok((
                    out.status.success(),
                    String::from_utf8_lossy(&out.stdout).to_string(),
                    String::from_utf8_lossy(&out.stderr).to_string(),
                ));
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(80)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("agy usage 超时 ({secs}s)"));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn run_sync(base: &mut ProviderUsage) -> FResult<ProviderUsage> {
    let cands = agy_candidates();
    if cands.is_empty() {
        return Err(FetchError::Auth(
            "未找到 agy CLI（请安装 Antigravity CLI 并登录）".into(),
        ));
    }
    let mut saw_outdated = false;
    let mut last_err: Option<FetchError> = None;

    for bin in cands {
        let (ok, stdout, stderr) = match run_usage_cmd(&bin, 25) {
            Ok(r) => r,
            Err(e) => {
                last_err = Some(FetchError::Other(e));
                continue;
            }
        };
        let combined = format!("{stderr}\n{stdout}");
        if combined.to_lowercase().contains("unexpected argument \"usage\"") {
            saw_outdated = true;
            continue;
        }
        // `agy` may print JSON even on non-zero exit (with status=ERROR); try parsing stdout first.
        if let Ok(v) = serde_json::from_str::<Value>(stdout.trim()) {
            debug_dump("antigravity", &v);
            base.source = Some("agy CLI".into());
            return parse(&v, base.clone());
        }
        let msg = stderr.trim();
        let detail = if !msg.is_empty() {
            msg
        } else if !stdout.trim().is_empty() {
            stdout.trim()
        } else if ok {
            "agy usage 返回空输出"
        } else {
            "agy usage 执行失败"
        };
        let snippet: String = detail.chars().take(180).collect();
        last_err = Some(classify_error(&snippet));
    }

    if saw_outdated && last_err.is_none() {
        return Err(FetchError::Other(
            "agy CLI 版本过低，不支持 usage --json（请运行 agy update 升级至 >= 1.5.22）".into(),
        ));
    }
    Err(last_err.unwrap_or_else(|| FetchError::Other("agy usage 查询失败".into())))
}

pub async fn fetch() -> ProviderUsage {
    let mut base = ProviderUsage::new("antigravity", "Antigravity");
    let res = tokio::task::spawn_blocking(move || {
        let r = run_sync(&mut base);
        (base, r)
    })
    .await;
    match res {
        Ok((base, r)) => finish(base, r),
        Err(e) => ProviderUsage::new("antigravity", "Antigravity")
            .status(crate::model::Status::Error(format!("任务失败: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_groups_orders_5h_first_and_skips_disabled() {
        let v = json!({
            "status": "SUCCESS",
            "command": {
                "name": "usage",
                "data": {
                    "groups": [
                        {
                            "name": "Gemini Models",
                            "buckets": [
                                {"id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.38, "reset_time": "2026-12-16T07:29:45Z"},
                                {"id": "gemini-5h", "window": "5h", "remaining_fraction": 0.99, "reset_time": "2026-12-15T17:59:04Z"}
                            ]
                        },
                        {
                            "name": "Claude and GPT models",
                            "buckets": [
                                {"id": "3p-weekly", "window": "weekly", "remaining_fraction": 0.0, "reset_time": "2026-12-17T15:12:44Z"},
                                {"id": "3p-5h", "window": "5h", "disabled": true, "remaining_fraction": 1.0}
                            ]
                        }
                    ]
                }
            }
        });
        let u = parse(&v, ProviderUsage::new("antigravity", "Antigravity")).unwrap();
        assert_eq!(u.windows.len(), 3);
        assert_eq!(u.windows[0].label, "Gemini 5 小时");
        assert_eq!(u.windows[0].kind, WindowKind::Session);
        assert!((u.windows[0].used_percent.unwrap() - 1.0).abs() < 1e-6);
        assert_eq!(u.windows[1].label, "Gemini 每周");
        assert_eq!(u.windows[1].kind, WindowKind::Weekly);
        assert!((u.windows[1].used_percent.unwrap() - 62.0).abs() < 1e-6);
        assert_eq!(u.windows[2].label, "Claude / GPT 每周");
        assert_eq!(u.windows[2].used_percent, Some(100.0));
        assert!(u.windows[2].resets_at.is_some());
    }

    #[test]
    fn drops_epoch_zero_reset_and_supports_flat_data_shape() {
        let v = json!({
            "status": "success",
            "data": {
                "groups": [
                    {
                        "id": "gemini-models",
                        "buckets": [
                            {"id": "5-hour", "remaining_fraction": 1.0, "reset_time": "1970-01-01T00:00:00Z"}
                        ]
                    }
                ]
            }
        });
        let u = parse(&v, ProviderUsage::new("antigravity", "Antigravity")).unwrap();
        assert_eq!(u.windows.len(), 1);
        assert_eq!(u.windows[0].used_percent, Some(0.0));
        assert!(u.windows[0].resets_at.is_none());
    }

    #[test]
    fn maps_auth_error_status() {
        let v = json!({"status": "ERROR", "error": "Not logged in. Please sign in first."});
        let err = parse(&v, ProviderUsage::new("antigravity", "Antigravity")).unwrap_err();
        assert!(matches!(err, FetchError::Auth(_)));
    }
}
