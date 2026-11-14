use super::detect;
use super::types::{SessionState, WatchedSession, Watcher};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

/// Devin Desktop: per-session ACP transcripts in
/// ~/Library/Application Support/Devin/User/acp-messages/<hash>.db
/// (messages(position,kind,payload), meta(key,value) — meta.info carries `title`).
///
/// Nudge goes through the bundled `devin acp` stdio server, not `devin -r`:
/// `auth login` only stores a Devin session-token while `-p` needs a Windsurf
/// api_key, so the CLI path always ends in "Login canceled". The ACP server
/// instead accepts `authenticate{methodId:"devin-browser"}` with the on-disk
/// session token and then honors session/list, session/load and session/prompt.
#[derive(Default)]
pub struct Devin {
    /// db path → (session id, cwd), resolved via ACP `session/list`.
    resolved: Mutex<HashMap<String, (String, String)>>,
}

fn acp_dir() -> std::path::PathBuf {
    crate::secrets::vscdb::app_support("Devin").join("User/acp-messages")
}

fn devin_bin() -> Option<String> {
    detect::find_bin("devin", &["/Applications/Devin.app/Contents/Resources/app/extensions/windsurf/devin/bin/devin"])
}

/// Mid-turn kinds: agent still owed a step when the file went silent.
fn unfinished(kind: &str) -> bool {
    matches!(kind, "tool_call" | "agent_thought" | "plan" | "user_message")
}

fn read_session(db: &Path) -> Option<(Option<String>, Option<String>)> {
    let c = crate::secrets::vscdb::open_readonly(db)?;
    let kind: Option<String> = c.query_row("select kind from messages order by position desc limit 1", [], |r| r.get(0)).optional().ok().flatten();
    let info: Option<String> = c.query_row("select value from meta where key = 'info'", [], |r| r.get(0)).optional().ok().flatten();
    let title = info.and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v["title"].as_str().map(str::to_string));
    Some((kind, title))
}

/// Minimal JSON-RPC stdio client for `devin acp`. Requests are sent on stdin;
/// a reader thread forwards stdout lines over a channel so calls can time out.
struct Acp {
    child: Child,
    stdin: std::process::ChildStdin,
    lines: mpsc::Receiver<String>,
    next_id: u64,
}

impl Acp {
    fn spawn(bin: &str) -> Result<Self, String> {
        let mut child = Command::new(bin)
            .arg("acp")
            .env("ACP_BACKEND", "windsurf")
            .env("WINDSURF_IDE_TYPE", "windsurf")
            .env("WINDSURF_CODEIUM_DIR", detect::home().join(".codeium/windsurf"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("启动 devin acp 失败: {e}"))?;
        let stdout: ChildStdout = child.stdout.take().ok_or("devin acp 无 stdout")?;
        let stdin = child.stdin.take().ok_or("devin acp 无 stdin")?;
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for l in BufReader::new(stdout).lines() {
                let Ok(l) = l else { break };
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        Ok(Acp { child, stdin, lines, next_id: 0 })
    }

    /// Send a request, skip notifications, return the result or error payload.
    fn rpc(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        let req = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.stdin, "{req}").map_err(|e| format!("acp 写入失败: {e}"))?;
        self.stdin.flush().map_err(|e| e.to_string())?;
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(format!("acp {method} 超时"));
            }
            match self.lines.recv_timeout(left.min(Duration::from_secs(1))) {
                Ok(l) => {
                    let Ok(j) = serde_json::from_str::<Value>(&l) else { continue };
                    if j.get("id").and_then(Value::as_u64) != Some(id) {
                        continue; // notification or another response
                    }
                    if let Some(err) = j.get("error") {
                        return Err(format!("acp {method}: {}", err["message"].as_str().unwrap_or("未知错误")));
                    }
                    return Ok(j["result"].clone());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err("devin acp 已退出".into()),
            }
        }
    }

    fn notify(&mut self, method: &str) {
        let _ = writeln!(self.stdin, "{}", json!({"jsonrpc": "2.0", "method": method, "params": {}}));
        let _ = self.stdin.flush();
    }
}

impl Drop for Acp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Handshake shared by every ACP call: initialize + authenticate.
fn acp_connect(bin: &str) -> Result<Acp, String> {
    let mut acp = Acp::spawn(bin)?;
    acp.rpc(
        "initialize",
        json!({"protocolVersion": 1,
               "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
               "clientInfo": {"name": "agentusage", "version": "0.1"}}),
        Duration::from_secs(15),
    )?;
    acp.notify("notifications/initialized");
    acp.rpc("authenticate", json!({"methodId": "devin-browser"}), Duration::from_secs(30))
        .map_err(|e| format!("acp 认证失败: {e}"))?;
    Ok(acp)
}

/// title → (sessionId, cwd) from ACP `session/list`.
fn list_sessions(acp: &mut Acp) -> Result<HashMap<String, (String, String)>, String> {
    let r = acp.rpc("session/list", json!({}), Duration::from_secs(20))?;
    let mut map = HashMap::new();
    for s in r["sessions"].as_array().into_iter().flatten() {
        if let (Some(id), Some(title)) = (s["sessionId"].as_str(), s["title"].as_str()) {
            map.insert(title.to_string(), (id.to_string(), s["cwd"].as_str().unwrap_or_default().to_string()));
        }
    }
    Ok(map)
}

impl Watcher for Devin {
    fn id(&self) -> &'static str {
        "devin"
    }

    fn scan(&mut self) -> Vec<WatchedSession> {
        let now = detect::now();
        let files = detect::recent_files(&acp_dir(), |p| p.extension().is_some_and(|e| e == "db"));
        let app_alive = !detect::procs("Devin.app/Contents/MacOS/Devin").is_empty();
        let mut out = vec![];
        for f in files.into_iter().take(30) {
            // Streaming output lands in the WAL file first; its mtime is the live
            // activity signal. The base .db mtime only moves on checkpoint.
            let wal = f.with_file_name(format!("{}-wal", f.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
            let mt = detect::mtime(&f).max(detect::mtime(&wal));
            if now - mt > 86400 {
                continue;
            }
            let Some((kind, title)) = read_session(&f) else { continue };
            let mut s = WatchedSession::new("devin", f.to_string_lossy().to_string());
            s.last_activity = mt;
            s.title = title;
            let mid_turn = kind.as_deref().is_some_and(unfinished);
            let stale = now - mt > 180;
            (s.state, s.reason) = match (mid_turn, stale, app_alive) {
                (false, _, _) => (SessionState::Idle, format!("回合已结束（{kind:?}）")),
                (_, false, _) => (SessionState::Running, "活动正常".into()),
                (true, true, true) => (SessionState::Stalled, format!("回合未完成（末尾 {}）且无进展", kind.unwrap_or_default())),
                (true, true, false) => (SessionState::Stopped, "回合未完成且 Devin 进程已退出".into()),
            };
            out.push(s);
        }
        out
    }

    fn nudge(&self, s: &WatchedSession, text: &str) -> Result<String, String> {
        let bin = devin_bin().ok_or("未找到 devin CLI")?;
        let mut acp = acp_connect(&bin)?;
        // Resolve db → sessionId + cwd via ACP session/list titles (cached).
        let cached = self.resolved.lock().map(|m| m.get(&s.id).cloned()).unwrap_or_default();
        let (sid, cwd) = match cached {
            Some(v) => v,
            None => {
                let title = s.title.clone().ok_or("会话无标题，无法定位 id")?;
                let all = list_sessions(&mut acp)?;
                let v = all.get(&title).cloned().ok_or("session/list 中未找到该会话")?;
                if let Ok(mut m) = self.resolved.lock() {
                    m.insert(s.id.clone(), v.clone());
                }
                v
            }
        };
        // Load then prompt. A stalled session is usually still locked by
        // Devin.app's own acp server; take it over with force close + reload.
        let mut load = acp.rpc(
            "session/load",
            json!({"sessionId": sid, "cwd": cwd, "mcpServers": []}),
            Duration::from_secs(60),
        );
        if load.is_err() {
            let _ = acp.rpc(
                "session/close",
                json!({"sessionId": sid, "_meta": {"cognition.ai/force": true}}),
                Duration::from_secs(30),
            );
            load = acp.rpc(
                "session/load",
                json!({"sessionId": sid, "cwd": cwd, "mcpServers": []}),
                Duration::from_secs(60),
            );
        }
        if let Err(e) = &load {
            return Err(format!("会话加载失败: {e}"));
        }
        match acp.rpc(
            "session/prompt",
            json!({"sessionId": sid, "prompt": [{"type": "text", "text": text}]}),
            Duration::from_secs(90),
        ) {
            Ok(r) => Ok(format!("已注入并恢复生成（{:?}）", r["stopReason"].as_str().unwrap_or("end_turn"))),
            Err(e) if e.contains("超时") => Ok("已投递，等待生成".into()),
            Err(e) => Err(format!("催促注入失败: {e}")),
        }
    }
}
