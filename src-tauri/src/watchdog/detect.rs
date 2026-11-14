use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Unix mtime of a file (0 on error).
pub fn mtime(p: &Path) -> i64 {
    fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Read the last ~64KB of a jsonl file and return parsed JSON lines.
pub fn tail_jsonl(p: &Path) -> Vec<serde_json::Value> {
    let Ok(f) = fs::File::open(p) else { return vec![] };
    use std::io::{Read, Seek, SeekFrom};
    let mut f = f;
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if f.seek(SeekFrom::End(-(len.min(65536) as i64))).is_err() {
        return vec![];
    }
    let mut buf = String::new();
    if f.read_to_string(&mut buf).is_err() {
        return vec![];
    }
    buf.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// Recursively collect files under `root` matching `pred`, newest first.
pub fn recent_files(root: &Path, pred: impl Fn(&Path) -> bool + Copy) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if pred(&p) {
                out.push(p);
            }
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
    out
}

/// PIDs + command lines whose args contain `needle` (excluding our own process).
pub fn procs(needle: &str) -> Vec<(i32, String)> {
    let Ok(out) = std::process::Command::new("ps").args(["-axo", "pid=,args="]).output() else { return vec![] };
    let me = std::process::id() as i32;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let (pid, args) = l.split_once(char::is_whitespace)?;
            let pid: i32 = pid.trim().parse().ok()?;
            (pid != me && args.contains(needle)).then(|| (pid, args.to_string()))
        })
        .collect()
}

/// True when any live process matches. `extra` also filters the args.
pub fn proc_alive(needle: &str, extra: Option<&str>) -> bool {
    procs(needle).iter().any(|(_, a)| extra.is_none_or(|x| a.contains(x)))
}

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// Resolve a CLI binary: PATH first, then common install locations + `extra` candidates.
/// App bundles get a minimal PATH from launchd, so PATH lookup alone is not enough.
pub fn find_bin(name: &str, extra: &[&str]) -> Option<String> {
    if let Ok(out) = std::process::Command::new("/usr/bin/which").arg(name).output() {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(p);
            }
        }
    }
    let h = home();
    let mut cands: Vec<PathBuf> = extra.iter().map(PathBuf::from).collect();
    cands.extend(["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"].iter().map(|d| Path::new(d).join(name)));
    cands.push(h.join(format!(".local/bin/{name}")));
    // nvm-installed node shims.
    if let Ok(rd) = fs::read_dir(h.join(".nvm/versions/node")) {
        for e in rd.flatten() {
            cands.push(e.path().join(format!("bin/{name}")));
        }
    }
    cands.into_iter().find(|p| p.is_file()).map(|p| p.to_string_lossy().to_string())
}
