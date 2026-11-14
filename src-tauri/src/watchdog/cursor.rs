use super::detect;
use super::types::{SessionState, WatchedSession, Watcher};
use std::path::Path;

/// Cursor: conversation index at User/globalStorage/conversation-search.db
/// (conversations.updated_at, unix ms) + agent worker pids/logs in
/// anysphere.cursor-agent-worker/. No public session-state API → conservative:
/// flag only stale conversations while workers are gone or silent.
/// Injection = Accessibility keystroke into the Cursor window (experimental).
pub struct Cursor;

fn gs() -> std::path::PathBuf {
    crate::secrets::vscdb::app_support("Cursor").join("User/globalStorage")
}

fn worker_pids_alive(dir: &Path) -> bool {
    // Filenames look like `cursor-agent-worker-<hash>.<pid>.pid`.
    detect::recent_files(dir, |p| p.extension().is_some_and(|e| e == "pid"))
        .iter()
        .filter_map(|p| p.file_stem().and_then(|s| s.to_string_lossy().rsplit('.').next().and_then(|n| n.parse::<i32>().ok())))
        .any(libc_kill)
}

#[cfg(target_os = "macos")]
fn libc_kill(pid: i32) -> bool {
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    unsafe { kill(pid, 0) == 0 }
}

#[cfg(not(target_os = "macos"))]
fn libc_kill(_pid: i32) -> bool {
    false
}

impl Watcher for Cursor {
    fn id(&self) -> &'static str {
        "cursor"
    }

    fn scan(&mut self) -> Vec<WatchedSession> {
        let now = detect::now();
        let db = gs().join("conversation-search.db");
        let workers = gs().join("anysphere.cursor-agent-worker");
        let alive = worker_pids_alive(&workers) || detect::proc_alive("Cursor", Some("Cursor.app"));
        let mut out = vec![];
        if let Some(c) = crate::secrets::vscdb::open_readonly(&db) {
            let mut st = match c.prepare("select id, title, updated_at from conversations order by updated_at desc limit 20") {
                Ok(s) => s,
                Err(_) => return out,
            };
            let rows = st
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .collect::<Vec<_>>();
            for (id, title, updated_ms) in rows {
                let mt = updated_ms / 1000;
                if now - mt > 86400 {
                    continue;
                }
                let mut s = WatchedSession::new("cursor", id);
                s.title = Some(title);
                s.last_activity = mt;
                let stale = now - mt > 180;
                (s.state, s.reason) = match (stale, alive) {
                    (false, _) => (SessionState::Running, "活动正常".into()),
                    (true, true) => (SessionState::Idle, "会话静止（无法判定回合状态）".into()),
                    (true, false) => (SessionState::Stopped, "会话静止且 Cursor agent 进程已退出".into()),
                };
                out.push(s);
            }
        }
        out
    }

    fn nudge(&self, _s: &WatchedSession, text: &str) -> Result<String, String> {
        super::inject::ax_keystroke("Cursor", text)
    }
}
