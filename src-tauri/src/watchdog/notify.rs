/// macOS notification via osascript (no extra deps).
pub fn notify(title: &str, body: &str) {
    let t = esc(title);
    let b = esc(body);
    let _ = std::process::Command::new("osascript")
        .args(["-e", &format!("display notification \"{b}\" with title \"{t}\"")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
