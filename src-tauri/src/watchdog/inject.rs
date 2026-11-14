use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// Run a CLI nudge (e.g. `claude -r <id> -p "continue"`) in the background.
/// Spawn success alone lies about delivery: CLIs fail fast on auth errors while the
/// session resumes minutes later. We peek at the child's output for up to 15s; an
/// early exit or an auth/error marker in the log is reported as failure.
pub fn cli(program: &str, args: &[String], cwd: Option<&str>) -> Result<String, String> {
    let mut c = Command::new(program);
    c.args(args).stdin(std::process::Stdio::null());
    // stdout/stderr to a per-invocation log so failures are diagnosable.
    let log = std::env::temp_dir().join(format!("agentusage-nudge-{}.log", std::process::id()));
    if let Ok(f) = std::fs::File::create(&log) {
        c.stdout(f.try_clone().map_err(|e| e.to_string())?).stderr(f);
    } else {
        c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    }
    if let Some(d) = cwd.filter(|d| Path::new(d).is_dir()) {
        c.current_dir(d);
    }
    let mut child = c.spawn().map_err(|e| format!("启动 {program} 失败: {e}"))?;
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        let out = std::fs::read_to_string(&log).unwrap_or_default();
        if let Some(bad) = ["login canceled", "not logged in", "unauthorized", "401"].iter().find(|m| out.to_lowercase().contains(*m)) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{program} 凭据失效（{bad}），需重新登录 CLI"));
        }
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => return Err(format!("{program} 退出码 {status}: {}", out.trim().chars().take(120).collect::<String>())),
            Ok(Some(_)) => return Ok(format!("{program} 已执行完毕")),
            Ok(None) if std::time::Instant::now() >= deadline => return Ok(format!("{program} 投递中（日志 {}）", log.display())),
            Ok(None) => std::thread::sleep(Duration::from_millis(300)),
            Err(e) => return Err(format!("{program}: {e}")),
        }
    }
}

/// Accessibility check: are UI elements (keystroke injection) enabled?
pub fn ax_trusted() -> bool {
    Command::new("osascript")
        .args(["-e", "tell application \"System Events\" to return UI elements enabled"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
        .unwrap_or(false)
}

/// Type `text` + Enter into the frontmost window of `app` via System Events.
/// Requires Accessibility permission; returns Err when untrusted.
pub fn ax_keystroke(app: &str, text: &str) -> Result<String, String> {
    if !ax_trusted() {
        return Err("未授予辅助功能权限（系统设置 → 隐私与安全性 → 辅助功能）".into());
    }
    let t = text.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "tell application \"{app}\" to activate\ndelay 0.6\ntell application \"System Events\"\nkeystroke \"{t}\"\nkey code 36\nend tell"
    );
    let out = Command::new("osascript").args(["-e", &script]).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(format!("已向 {app} 键入 \"{text}\""))
    } else {
        Err(format!("AX 注入失败: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

pub fn run_timeout(program: &str, args: &[&str], cwd: Option<&str>, secs: u64) -> Result<String, String> {
    let mut c = Command::new(program);
    c.args(args).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    if let Some(d) = cwd.filter(|d| Path::new(d).is_dir()) {
        c.current_dir(d);
    }
    let mut child = c.spawn().map_err(|e| format!("{program}: {e}"))?;
    let deadline = std::time::Instant::now() + Duration::from_secs(secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child.wait_with_output().map_err(|e| e.to_string())?;
                return Ok(String::from_utf8_lossy(&out.stdout).to_string());
            }
            Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} 超时 ({secs}s)"));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}
