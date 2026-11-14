pub mod claude;
pub mod codex;
pub mod cursor;
pub mod detect;
pub mod devin;
pub mod inject;
pub mod notify;
pub mod types;
pub mod workbuddy;

use crate::settings::Settings;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use types::{SessionState, WatchEvent, WatchedSession, Watcher};

pub const WATCHABLE: &[(&str, &str)] = &[
    ("devin", "Devin"),
    ("claude", "Claude Code"),
    ("codex", "Codex"),
    ("cursor", "Cursor"),
    ("workbuddy", "WorkBuddy"),
];

fn make_watchers() -> HashMap<&'static str, Box<dyn Watcher>> {
    let mut m: HashMap<&'static str, Box<dyn Watcher>> = HashMap::new();
    m.insert("devin", Box::new(devin::Devin::default()));
    m.insert("claude", Box::new(claude::Claude));
    m.insert("codex", Box::new(codex::Codex));
    m.insert("cursor", Box::new(cursor::Cursor));
    m.insert("workbuddy", Box::new(workbuddy::WorkBuddy));
    m
}

fn key(agent: &str, id: &str) -> String {
    format!("{agent}:{id}")
}

#[derive(Clone, serde::Serialize)]
pub struct WatchdogView {
    pub sessions: Vec<WatchedSession>,
    pub events: Vec<WatchEvent>,
    pub ax_trusted: bool,
    pub watchable: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Watchdog {
    sessions: Mutex<HashMap<String, WatchedSession>>,
    events: Mutex<Vec<WatchEvent>>,
}

impl Watchdog {
    fn log(&self, agent: &str, session: &str, kind: &str, detail: &str) {
        let mut ev = self.events.lock().unwrap();
        ev.push(WatchEvent { at: detect::now(), agent: agent.into(), session: session.into(), kind: kind.into(), detail: detail.into() });
        if ev.len() > 200 {
            let drop = ev.len() - 200;
            ev.drain(0..drop);
        }
    }

    pub fn view(&self) -> WatchdogView {
        let mut sessions: Vec<WatchedSession> = self.sessions.lock().unwrap().values().cloned().collect();
        sessions.sort_by_key(|s| std::cmp::Reverse(s.last_activity));
        let events = self.events.lock().unwrap().clone();
        WatchdogView {
            sessions,
            events: events.into_iter().rev().take(50).collect(),
            ax_trusted: inject::ax_trusted(),
            watchable: WATCHABLE.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        }
    }

    /// User cancelled the pending nudge for one session.
    pub fn dismiss(&self, agent: &str, id: &str) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&key(agent, id)) {
            s.dismissed = true;
            s.pending_nudge_at = None;
        }
    }

    /// Manual nudge from the UI.
    pub fn nudge_now(&self, agent: &str, id: &str, text: &str) -> Result<String, String> {
        let s = self.sessions.lock().unwrap().get(&key(agent, id)).cloned().ok_or("会话不存在")?;
        let mut watchers = make_watchers();
        let w = watchers.get_mut(agent).ok_or("未知 agent")?;
        let r = w.nudge(&s, text);
        match &r {
            Ok(d) => {
                self.log(agent, &s.title.clone().unwrap_or_else(|| s.id.clone()), "nudge", d);
                let mut m = self.sessions.lock().unwrap();
                if let Some(x) = m.get_mut(&key(agent, id)) {
                    x.nudges += 1;
                    x.pending_nudge_at = None;
                    x.cooldown_until = Some(detect::now() + 60);
                }
            }
            Err(e) => self.log(agent, &s.id, "nudge_failed", e),
        }
        r
    }

    /// One monitoring tick. Called from the tokio loop.
    pub fn tick(&self, app: &AppHandle) {
        let s = Settings::load();
        let m = &s.monitor;
        if !m.enabled || m.watched.is_empty() {
            self.sessions.lock().unwrap().clear();
            return;
        }
        let now = detect::now();
        let stale_after = m.stall_minutes.max(1) as i64 * 60;
        let mut watchers = make_watchers();
        let mut merged: HashMap<String, WatchedSession> = HashMap::new();
        for id in &m.watched {
            let Some(w) = watchers.get_mut(id.as_str()) else { continue };
            for sess in w.scan() {
                merged.insert(key(&sess.agent, &sess.id), sess);
            }
        }
        {
            let mut cur = self.sessions.lock().unwrap();
            // Carry over nudge bookkeeping from the previous scan.
            for (k, ns) in merged.iter_mut() {
                if let Some(old) = cur.get(k) {
                    ns.nudges = old.nudges;
                    ns.pending_nudge_at = old.pending_nudge_at;
                    ns.dismissed = old.dismissed;
                    ns.cooldown_until = old.cooldown_until;
                }
            }
            // Auto-inject only for these agents (GUI agents default to notify-only).
            let auto = |agent: &str| m.auto_nudge.iter().any(|a| a == agent);
            for (k, ns) in merged.iter_mut() {
                let suspicious = matches!(ns.state, SessionState::Stalled | SessionState::Stopped);
                let prev = cur.get(k);
                let was_suspicious = prev.is_some_and(|o| matches!(o.state, SessionState::Stalled | SessionState::Stopped));
                if suspicious && !was_suspicious {
                    // New suspicious episode.
                    ns.dismissed = false;
                    ns.nudges = 0;
                    let label = ns.title.clone().unwrap_or_else(|| ns.id.clone());
                    self.log(&ns.agent, &label, "suspicious", &ns.reason);
                    if auto(&ns.agent) {
                        ns.pending_nudge_at = Some(now + m.nudge_delay_secs.max(5) as i64);
                        notify::notify("AgentUsage 监工", &format!("{} 会话「{}」{}，{}s 后自动发送 {}", ns.agent, label, ns.reason, m.nudge_delay_secs, m.nudge_text));
                    } else {
                        notify::notify("AgentUsage 监工", &format!("{} 会话「{}」{}", ns.agent, label, ns.reason));
                    }
                }
                if !suspicious && was_suspicious {
                    ns.nudges = 0;
                    self.log(&ns.agent, &ns.id, "recovered", &format!("恢复活动（{}）", ns.reason));
                }
                // Cooldown expiry resets counters for the next episode.
                if ns.cooldown_until.is_some_and(|u| now > u) && !suspicious {
                    ns.cooldown_until = None;
                    ns.nudges = 0;
                }
            }
            // Fire due nudges (collect first to avoid holding the lock across spawn).
            let due: Vec<WatchedSession> = merged
                .values()
                .filter(|s| {
                    s.pending_nudge_at.is_some_and(|t| t <= now)
                        && !s.dismissed
                        && matches!(s.state, SessionState::Stalled | SessionState::Stopped)
                        && s.last_activity + stale_after <= now
                        && s.nudges < m.max_nudges
                        && s.cooldown_until.is_none_or(|u| u <= now)
                })
                .cloned()
                .collect();
            for sess in due {
                if let Some(w) = watchers.get_mut(sess.agent.as_str()) {
                    match w.nudge(&sess, &m.nudge_text) {
                        Ok(d) => {
                            self.log(&sess.agent, &sess.title.clone().unwrap_or_else(|| sess.id.clone()), "nudge", &d);
                            if let Some(x) = merged.get_mut(&key(&sess.agent, &sess.id)) {
                                x.nudges += 1;
                                x.pending_nudge_at = None;
                                x.cooldown_until = Some(now + m.cooldown_minutes.max(1) as i64 * 60);
                            }
                            notify::notify("AgentUsage 监工", &format!("已催促 {}：{}", sess.agent, d));
                        }
                        Err(e) => {
                            self.log(&sess.agent, &sess.id, "nudge_failed", &e);
                            if let Some(x) = merged.get_mut(&key(&sess.agent, &sess.id)) {
                                x.pending_nudge_at = None;
                                x.cooldown_until = Some(now + 300);
                            }
                            notify::notify("AgentUsage 监工", &format!("催促 {} 失败：{}", sess.agent, e));
                        }
                    }
                }
            }
            // Sessions that hit the nudge cap: notify once per cooldown window.
            for s in merged.values_mut().filter(|s| {
                matches!(s.state, SessionState::Stalled | SessionState::Stopped)
                    && s.nudges >= m.max_nudges
                    && !s.dismissed
                    && s.cooldown_until.is_none_or(|u| u <= now)
            }) {
                self.log(&s.agent, &s.id, "gave_up", "已达催促上限");
                notify::notify("AgentUsage 监工", &format!("{} 会话「{}」催促 {} 次仍无响应，请人工查看", s.agent, s.title.clone().unwrap_or_else(|| s.id.clone()), s.nudges));
                s.cooldown_until = Some(now + m.cooldown_minutes.max(1) as i64 * 60 * 6);
            }
            *cur = merged;
        }
        let _ = app.emit("watchdog-updated", self.view());
    }
}
