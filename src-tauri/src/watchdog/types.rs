use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    /// Activity within the stall window.
    Running,
    /// Turn finished or session idle; nothing wrong.
    Idle,
    /// Turn looks unfinished but no progress for stall_minutes.
    Stalled,
    /// Owning process is gone while the turn is unfinished.
    Stopped,
}

#[derive(Debug, Clone, Serialize)]
pub struct WatchedSession {
    pub agent: String,
    /// Session identifier (file path, uuid, or cli id).
    pub id: String,
    /// Working directory when known (needed to run `devin -r`, `claude -r`).
    pub cwd: Option<String>,
    pub title: Option<String>,
    pub state: SessionState,
    pub reason: String,
    /// Unix seconds of the last observed activity.
    pub last_activity: i64,
    /// Nudges already sent for this stall episode.
    pub nudges: u32,
    /// Unix secs when the pending auto-nudge fires (grace period).
    pub pending_nudge_at: Option<i64>,
    /// User cancelled the pending nudge / muted this session.
    pub dismissed: bool,
    /// Unix secs until which no further nudges are sent.
    pub cooldown_until: Option<i64>,
}

impl WatchedSession {
    pub fn new(agent: &str, id: String) -> Self {
        Self {
            agent: agent.into(),
            id,
            cwd: None,
            title: None,
            state: SessionState::Idle,
            reason: String::new(),
            last_activity: 0,
            nudges: 0,
            pending_nudge_at: None,
            dismissed: false,
            cooldown_until: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct WatchEvent {
    pub at: i64,
    pub agent: String,
    pub session: String,
    pub kind: String,
    pub detail: String,
}

/// One detection+injection implementation per agent.
pub trait Watcher: Send {
    fn id(&self) -> &'static str;
    /// Snapshot of sessions with state+reason. Mut self allows caching.
    fn scan(&mut self) -> Vec<WatchedSession>;
    /// Inject a nudge message. Returns a human-readable result detail.
    fn nudge(&self, session: &WatchedSession, text: &str) -> Result<String, String>;
}
