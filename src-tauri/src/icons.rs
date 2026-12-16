//! App icons for the floating balls: locate the agent's .app bundle, convert its .icns to a cached PNG.

use base64::Engine;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bundle_names(id: &str) -> &'static [&'static str] {
    match id {
        "codex" => &["Codex", "ChatGPT"],
        "claude" => &["Claude"],
        "cursor" => &["Cursor"],
        "devin" => &["Devin", "Windsurf"],
        "trae" => &["Trae", "Trae CN"],
        "codebuddy" => &["CodeBuddy", "CodeBuddy CN"],
        "workbuddy" => &["WorkBuddy"],
        "qoder" => &["Qoder"],
        "antigravity" => &["Antigravity", "Antigravity IDE", "Gemini"],
        _ => &[],
    }
}

fn app_dirs() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("/Applications")];
    if let Some(h) = dirs::home_dir() {
        v.push(h.join("Applications"));
    }
    v
}

fn find_app(id: &str) -> Option<PathBuf> {
    for name in bundle_names(id) {
        for d in app_dirs() {
            let p = d.join(format!("{name}.app"));
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    // Fallback: any bundle whose name starts with the id ("Trae Beta.app" etc.).
    app_dirs().into_iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()).find(|p| {
        let n = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_lowercase();
        n.starts_with(id) && n.ends_with(".app")
    })
}

fn icns_of(app: &Path) -> Option<PathBuf> {
    let res = app.join("Contents/Resources");
    let named = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleIconFile", "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| res.join(if s.ends_with(".icns") { s } else { format!("{s}.icns") }))
        .filter(|p| p.is_file());
    named.or_else(|| std::fs::read_dir(&res).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "icns")))
}

fn cache_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("com.agentusage.app/icons")
}

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}

/// PNG data URL of the agent's app icon, or None when the app isn't installed.
pub fn data_url(id: &str) -> Option<String> {
    let icns = icns_of(&find_app(id)?)?;
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let png = dir.join(format!("{id}.png"));
    let stale = match (mtime(&png), mtime(&icns)) {
        (Some(p), Some(i)) => p < i,
        _ => true,
    };
    if stale {
        let ok = Command::new("/usr/bin/sips").args(["-s", "format", "png", "-Z", "128"]).arg(&icns).arg("--out").arg(&png).output().ok()?.status.success();
        if !ok {
            return None;
        }
    }
    let bytes = std::fs::read(&png).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}
