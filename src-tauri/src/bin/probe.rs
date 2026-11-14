//! Prints every provider's normalized usage as JSON (no tokens). Usage:
//! `cargo run --bin probe [provider...]`, set AGENTUSAGE_DEBUG=1 to dump raw response shapes.
//! `cargo run --bin probe watch [agent...]` dumps watchdog session detection instead.
//! `cargo run --bin probe nudge devin <title> <text>` injects a prompt into a session.
use agentusage_lib::{providers, settings::Settings, watchdog};
use watchdog::types::{WatchedSession, Watcher};

#[tokio::main]
async fn main() {
    let s = Settings::load();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "nudge") {
        let (Some(agent), Some(title), Some(text)) = (args.get(1), args.get(2), args.get(3)) else {
            eprintln!("usage: probe nudge <agent> <title> <text>");
            return;
        };
        let w: Box<dyn Watcher> = match agent.as_str() {
            "devin" => Box::new(watchdog::devin::Devin::default()),
            other => {
                eprintln!("nudge probe only supports devin (got {other})");
                return;
            }
        };
        let mut s = WatchedSession::new("devin", "probe".into());
        s.title = Some(title.clone());
        match w.nudge(&s, text) {
            Ok(d) => println!("OK: {d}"),
            Err(e) => println!("FAIL: {e}"),
        }
        return;
    }
    if args.first().is_some_and(|a| a == "watch") {
        let ids: Vec<String> = args[1..].to_vec();
        let ids = if ids.is_empty() { watchdog::WATCHABLE.iter().map(|w| w.0.to_string()).collect() } else { ids };
        for id in ids {
            let mut w: Box<dyn watchdog::types::Watcher> = match id.as_str() {
                "devin" => Box::new(watchdog::devin::Devin::default()),
                "claude" => Box::new(watchdog::claude::Claude),
                "codex" => Box::new(watchdog::codex::Codex),
                "cursor" => Box::new(watchdog::cursor::Cursor),
                "workbuddy" => Box::new(watchdog::workbuddy::WorkBuddy),
                other => {
                    eprintln!("unknown watcher: {other}");
                    continue;
                }
            };
            println!("=== {id} ===");
            println!("{}", serde_json::to_string_pretty(&w.scan()).unwrap());
        }
        return;
    }
    let usage = if args.is_empty() {
        providers::fetch_all(&s).await
    } else {
        futures::future::join_all(args.iter().map(|id| providers::fetch_one(id, &s))).await
    };
    println!("{}", serde_json::to_string_pretty(&usage).unwrap());
}
