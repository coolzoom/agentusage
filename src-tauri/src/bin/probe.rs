//! Prints every provider's normalized usage as JSON (no tokens). Usage:
//! `cargo run --bin probe [provider...]`, set AGENTUSAGE_DEBUG=1 to dump raw response shapes.
use agentusage_lib::{providers, settings::Settings};

#[tokio::main]
async fn main() {
    let s = Settings::load();
    let ids: Vec<String> = std::env::args().skip(1).collect();
    let usage = if ids.is_empty() {
        providers::fetch_all(&s).await
    } else {
        futures::future::join_all(ids.iter().map(|id| providers::fetch_one(id, &s))).await
    };
    println!("{}", serde_json::to_string_pretty(&usage).unwrap());
}
