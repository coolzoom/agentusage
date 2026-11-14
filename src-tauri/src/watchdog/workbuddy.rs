use super::detect;
use super::types::{SessionState, WatchedSession, Watcher};

/// WorkBuddy (com.tencent.workbuddy.mac): no usable local session artifacts —
/// only app-process liveness. A single pseudo-session tracks the whole app.
/// Injection = Accessibility keystroke (experimental, off by default).
pub struct WorkBuddy;

impl Watcher for WorkBuddy {
    fn id(&self) -> &'static str {
        "workbuddy"
    }

    fn scan(&mut self) -> Vec<WatchedSession> {
        let alive = !detect::procs("workbuddy.mac").is_empty() || !detect::procs("WorkBuddy.app").is_empty();
        let now = detect::now();
        // App Support dir mtime is a rough activity signal.
        let dir = crate::secrets::vscdb::app_support("com.tencent.workbuddy.mac");
        let mt = detect::mtime(&dir).max(now - 86400);
        let mut s = WatchedSession::new("workbuddy", "app".to_string());
        s.title = Some("WorkBuddy 应用".into());
        s.last_activity = if alive { now } else { mt };
        (s.state, s.reason) = if alive { (SessionState::Running, "进程运行中".into()) } else { (SessionState::Stopped, "WorkBuddy 进程已退出".into()) };
        if alive {
            vec![s]
        } else {
            // Only report the crash when the app was seen recently (<24h).
            if now - mt < 86400 {
                vec![s]
            } else {
                vec![]
            }
        }
    }

    fn nudge(&self, _s: &WatchedSession, text: &str) -> Result<String, String> {
        super::inject::ax_keystroke("WorkBuddy", text)
    }
}
