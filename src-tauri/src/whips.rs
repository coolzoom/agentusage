//! Manual whip log (JSONL) and leaderboard aggregation.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

pub const ACTIONS: &[&str] = &["whip", "slap", "spank"];
pub const REASONS: &[&str] = &["lazy", "interrupted", "dumb", "mistake"];
const RECENT: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WhipRecord {
    /// Unix ms.
    pub at: i64,
    pub agent: String,
    pub action: String,
    pub reason: String,
    pub sessions: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AgentRank {
    pub agent: String,
    pub total: u32,
    pub by_reason: HashMap<String, u32>,
    pub by_action: HashMap<String, u32>,
    pub last_at: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct WhipStats {
    pub ranking: Vec<AgentRank>,
    pub recent: Vec<WhipRecord>,
}

fn path() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join("Library/Application Support/com.agentusage.app/whips.jsonl")
}

pub fn append(r: &WhipRecord) -> anyhow::Result<()> {
    let p = path();
    std::fs::create_dir_all(p.parent().unwrap())?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(p)?;
    writeln!(f, "{}", serde_json::to_string(r)?)?;
    Ok(())
}

pub fn parse(text: &str) -> Vec<WhipRecord> {
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn load() -> Vec<WhipRecord> {
    std::fs::read_to_string(path()).map(|t| parse(&t)).unwrap_or_default()
}

pub fn clear() -> anyhow::Result<()> {
    match std::fs::remove_file(path()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

pub fn stats(records: &[WhipRecord], since: Option<i64>) -> WhipStats {
    let picked: Vec<&WhipRecord> = records.iter().filter(|r| since.is_none_or(|s| r.at >= s)).collect();
    let mut map: HashMap<&str, AgentRank> = HashMap::new();
    for r in &picked {
        let e = map.entry(&r.agent).or_insert_with(|| AgentRank { agent: r.agent.clone(), total: 0, by_reason: HashMap::new(), by_action: HashMap::new(), last_at: 0 });
        e.total += 1;
        *e.by_reason.entry(r.reason.clone()).or_default() += 1;
        *e.by_action.entry(r.action.clone()).or_default() += 1;
        e.last_at = e.last_at.max(r.at);
    }
    let mut ranking: Vec<AgentRank> = map.into_values().collect();
    ranking.sort_by(|a, b| b.total.cmp(&a.total).then(b.last_at.cmp(&a.last_at)));
    let mut recent: Vec<WhipRecord> = picked.into_iter().cloned().collect();
    recent.sort_by_key(|r| std::cmp::Reverse(r.at));
    recent.truncate(RECENT);
    WhipStats { ranking, recent }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(at: i64, agent: &str, action: &str, reason: &str) -> WhipRecord {
        WhipRecord { at, agent: agent.into(), action: action.into(), reason: reason.into(), sessions: 1 }
    }

    #[test]
    fn parse_skips_bad_lines() {
        let line = serde_json::to_string(&rec(1, "claude", "whip", "lazy")).unwrap();
        let v = parse(&format!("{line}\nnot json\n\n{line}"));
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn ranking_sorted_and_aggregated() {
        let rs = vec![rec(1, "claude", "whip", "lazy"), rec(2, "devin", "slap", "dumb"), rec(3, "claude", "spank", "lazy"), rec(4, "codex", "whip", "mistake")];
        let s = stats(&rs, None);
        assert_eq!(s.ranking.iter().map(|r| r.agent.as_str()).collect::<Vec<_>>(), ["claude", "codex", "devin"]);
        let c = &s.ranking[0];
        assert_eq!((c.total, c.by_reason["lazy"], c.by_action["spank"], c.last_at), (2, 2, 1, 3));
        assert_eq!(s.recent[0].at, 4);
    }

    #[test]
    fn since_filters() {
        let rs = vec![rec(1, "claude", "whip", "lazy"), rec(10, "devin", "whip", "lazy")];
        let s = stats(&rs, Some(5));
        assert_eq!(s.ranking.len(), 1);
        assert_eq!(s.ranking[0].agent, "devin");
        assert_eq!(s.recent.len(), 1);
    }
}
