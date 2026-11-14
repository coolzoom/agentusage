use super::detect;
use super::types::{SessionState, WatchedSession, Watcher};
use serde_json::Value;
use std::path::Path;

/// Codex CLI: ~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl.
pub struct Codex;

fn sessions_dir() -> std::path::PathBuf {
    detect::home().join(".codex/sessions")
}

/// True when a task_started has no matching task_complete/turn_aborted after it.
fn turn_unfinished(lines: &[Value]) -> bool {
    let last = lines.iter().rev().find_map(|v| {
        let t = v["payload"]["type"].as_str()?;
        (v["type"].as_str() == Some("event_msg") && matches!(t, "task_started" | "task_complete" | "turn_aborted")).then_some(t)
    });
    last == Some("task_started")
}

fn session_title(lines: &[Value]) -> Option<String> {
    for v in lines {
        let p = &v["payload"];
        if p["type"].as_str() == Some("message") && p["role"].as_str() == Some("user") {
            if let Some(s) = p["content"].as_array()?.iter().find_map(|c| c["text"].as_str()) {
                let t = s.trim();
                if !t.is_empty() && !t.starts_with('<') {
                    return Some(t.chars().take(40).collect());
                }
            }
        }
    }
    None
}

impl Watcher for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn scan(&mut self) -> Vec<WatchedSession> {
        let now = detect::now();
        let files = detect::recent_files(&sessions_dir(), |p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("rollout-") && n.to_string_lossy().ends_with(".jsonl")));
        let codex_alive = detect::proc_alive("codex", None) || !detect::procs("Codex.app").is_empty();
        let mut out = vec![];
        for f in files.into_iter().take(30) {
            let mt = detect::mtime(&f);
            if now - mt > 86400 {
                continue;
            }
            let lines = detect::tail_jsonl(&f);
            let meta = lines.iter().find(|v| v["type"].as_str() == Some("session_meta"));
            let id = meta.and_then(|v| v["payload"]["id"].as_str().map(str::to_string)).unwrap_or_else(|| f.file_stem().unwrap_or_default().to_string_lossy().to_string());
            let mut s = WatchedSession::new("codex", id);
            s.last_activity = mt;
            s.cwd = meta.and_then(|v| v["payload"]["cwd"].as_str().map(str::to_string));
            s.title = session_title(&lines).or_else(|| s.cwd.as_deref().and_then(|c| Path::new(c).file_name()).map(|n| n.to_string_lossy().to_string()));
            let unfinished = turn_unfinished(&lines);
            let stale = now - mt > 180;
            (s.state, s.reason) = match (unfinished, stale, codex_alive) {
                (false, _, _) => (SessionState::Idle, "回合已结束".into()),
                (_, false, _) => (SessionState::Running, "活动正常".into()),
                (true, true, true) => (SessionState::Stalled, "回合未完成且无进展".into()),
                (true, true, false) => (SessionState::Stopped, "回合未完成且 codex 进程已退出".into()),
            };
            out.push(s);
        }
        out
    }

    fn nudge(&self, s: &WatchedSession, text: &str) -> Result<String, String> {
        // `codex exec resume <id> "text" --json` continues headlessly.
        let bin = detect::find_bin("codex", &["/Applications/Codex.app/Contents/Resources/codex", "/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex"]).ok_or("未找到 codex CLI")?;
        super::inject::cli(&bin, &["exec".into(), "resume".into(), s.id.clone(), text.into(), "--json".into()], s.cwd.as_deref())
    }
}
