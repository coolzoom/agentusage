pub mod antigravity;
pub mod claude;
pub mod codebuddy;
pub mod codex;
pub mod cursor;
pub mod devin;
pub mod qoder;
pub mod trae;
pub mod workbuddy;

use crate::model::{ProviderUsage, Status};
use crate::settings::Settings;
use std::time::Duration;

pub const PROVIDERS: &[(&str, &str)] = &[
    ("codex", "ChatGPT Codex"),
    ("claude", "Claude"),
    ("cursor", "Cursor"),
    ("devin", "Devin"),
    ("trae", "Trae"),
    ("codebuddy", "CodeBuddy"),
    ("workbuddy", "WorkBuddy"),
    ("qoder", "Qoder"),
    ("antigravity", "Antigravity"),
];

pub const BROWSER_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

pub fn client() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(15)).user_agent(BROWSER_UA).build().expect("http client")
}

/// Error type distinguishing "credential rejected / missing" from transient failures.
#[derive(Debug)]
pub enum FetchError {
    Auth(String),
    Other(String),
}

impl<E: std::error::Error> From<E> for FetchError {
    fn from(e: E) -> Self {
        let mut msg = e.to_string();
        let mut src = e.source();
        while let Some(s) = src {
            msg.push_str(&format!(": {s}"));
            src = s.source();
        }
        FetchError::Other(msg)
    }
}

pub type FResult<T> = Result<T, FetchError>;

pub async fn check(resp: reqwest::Response) -> FResult<serde_json::Value> {
    let status = resp.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(FetchError::Auth(format!("凭据被拒绝 (HTTP {status})")));
    }
    let text = resp.text().await?;
    if !status.is_success() {
        return Err(FetchError::Other(format!("HTTP {status}: {}", text.chars().take(160).collect::<String>())));
    }
    serde_json::from_str(&text).map_err(|e| FetchError::Other(format!("响应解析失败: {e}")))
}

/// When AGENTUSAGE_DEBUG is set, prints the JSON shape with long strings redacted.
pub fn debug_dump(tag: &str, v: &serde_json::Value) {
    if std::env::var_os("AGENTUSAGE_DEBUG").is_none() {
        return;
    }
    fn redact(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::String(s) if s.len() > 48 => serde_json::Value::String(format!("<str {}>", s.len())),
            serde_json::Value::Array(a) => a.iter().take(6).map(redact).collect(),
            serde_json::Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), redact(v))).collect(),
            v => v.clone(),
        }
    }
    eprintln!("[{tag}] {}", serde_json::to_string_pretty(&redact(v)).unwrap_or_default());
}

pub fn finish(mut base: ProviderUsage, r: FResult<ProviderUsage>) -> ProviderUsage {
    match r {
        Ok(u) => u,
        Err(FetchError::Auth(m)) => {
            base.status = Status::NotLoggedIn(m);
            base
        }
        Err(FetchError::Other(m)) => {
            base.status = Status::Error(m);
            base
        }
    }
}

pub async fn fetch_one(id: &str, s: &Settings) -> ProviderUsage {
    let http = client();
    let fut = async {
        match id {
            "codex" => codex::fetch(&http).await,
            "claude" => claude::fetch(&http, s).await,
            "cursor" => cursor::fetch(&http, s).await,
            "devin" => devin::fetch(&http).await,
            "trae" => trae::fetch(&http, s).await,
            "codebuddy" => codebuddy::fetch(&http, s).await,
            "workbuddy" => workbuddy::fetch(&http, s).await,
            "qoder" => qoder::fetch(&http, s).await,
            "antigravity" => antigravity::fetch().await,
            _ => ProviderUsage::new(id, id).status(Status::Error("unknown provider".into())),
        }
    };
    let name = PROVIDERS.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or(id);
    match tokio::time::timeout(Duration::from_secs(40), fut).await {
        Ok(u) => u,
        Err(_) => ProviderUsage::new(id, name).status(Status::Error("请求超时".into())),
    }
}

pub async fn fetch_all(s: &Settings) -> Vec<ProviderUsage> {
    let ids: Vec<&str> = s.ordered_ids().into_iter().filter(|id| s.is_enabled(id)).collect();
    futures::future::join_all(ids.into_iter().map(|id| fetch_one(id, s))).await
}
