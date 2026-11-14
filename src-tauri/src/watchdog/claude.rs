use super::detect;
use super::types::{SessionState, WatchedSession, Watcher};
use serde_json::Value;
use std::path::Path;

/// Claude Code: ~/.claude/projects/<dir>/*.jsonl transcripts.
/// Top-level session files only (skip subagents/ children).
pub struct Claude;

fn project_dir() -> std::path::PathBuf {
    detect::home().join(".claude/projects")
}

/// Last meaningful record: skip bookkeeping kinds.
fn last_meaningful(lines: &[Value]) -> Option<&Value> {
    lines.iter().rev().find(|v| matches!(v["type"].as_str(), Some("user" | "assistant" | "last-prompt")))
}

/// True when the transcript ends mid-turn (agent still owed a step).
fn turn_unfinished(rec: &Value) -> bool {
    match rec["type"].as_str() {
        // User prompt sent, nothing back yet.
        Some("last-prompt") => true,
        Some("user") => {
            // tool_result entries are mid-turn; plain text is a fresh prompt.
            true
        }
        Some("assistant") => {
            let m = &rec["message"];
            matches!(m["stop_reason"].as_str(), Some("tool_use"))
                || m["content"].as_array().is_some_and(|c| c.iter().any(|x| x["type"].as_str() == Some("tool_use")))
        }
        _ => false,
    }
}

fn session_title(lines: &[Value]) -> Option<String> {
    // First user text message is a decent label.
    for v in lines.iter().take(200) {
        if v["type"].as_str() == Some("user") {
            if let Some(s) = v["message"]["content"].as_str().or_else(|| {
                v["message"]["content"].as_array()?.iter().find_map(|c| (c["type"].as_str() == Some("text")).then(|| c["text"].as_str())).flatten()
            }) {
                return Some(s.chars().take(40).collect());
            }
        }
    }
    None
}

impl Watcher for Claude {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn scan(&mut self) -> Vec<WatchedSession> {
        let now = detect::now();
        let files = detect::recent_files(&project_dir(), |p| {
            p.extension().is_some_and(|e| e == "jsonl") && p.parent().is_some_and(|d| d.file_name().is_some_and(|n| n != "subagents"))
        });
        let claude_alive = !detect::procs("/claude").is_empty() || detect::proc_alive("claude", None);
        let mut out = vec![];
        for f in files.into_iter().take(30) {
            let mt = detect::mtime(&f);
            if now - mt > 86400 {
                continue;
            }
            let mut s = WatchedSession::new("claude", f.file_stem().unwrap_or_default().to_string_lossy().to_string());
            s.last_activity = mt;
            let lines = detect::tail_jsonl(&f);
            s.cwd = lines.iter().find_map(|v| v["cwd"].as_str().map(str::to_string));
            s.title = session_title(&lines).or_else(|| s.cwd.as_deref().and_then(|c| Path::new(c).file_name()).map(|n| n.to_string_lossy().to_string()));
            let unfinished = last_meaningful(&lines).is_some_and(turn_unfinished);
            let stale = now - mt > 180; // refined by engine's stall_minutes for nudges
            (s.state, s.reason) = match (unfinished, stale, claude_alive) {
                (false, _, _) => (SessionState::Idle, "回合已结束".into()),
                (_, false, _) => (SessionState::Running, "活动正常".into()),
                (true, true, true) => (SessionState::Stalled, "回合未完成且无进展".into()),
                (true, true, false) => (SessionState::Stopped, "回合未完成且 claude 进程已退出".into()),
            };
            out.push(s);
        }
        out
    }

    fn nudge(&self, s: &WatchedSession, text: &str) -> Result<String, String> {
        // `claude -r <id> -p "text"` resumes the session headlessly.
        let bin = detect::find_bin("claude", &[]).ok_or("未找到 claude CLI")?;
        super::inject::cli(&bin, &["-r".into(), s.id.clone(), "-p".into(), text.into()], s.cwd.as_deref())
    }
}
