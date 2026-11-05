use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::path::{Path, PathBuf};

pub fn app_support(app: &str) -> PathBuf {
    dirs::home_dir().unwrap_or_default().join("Library/Application Support").join(app)
}

pub fn global_state_db(app: &str) -> PathBuf {
    app_support(app).join("User/globalStorage/state.vscdb")
}

/// Opens a SQLite DB owned by another app without writing to it. Falls back to a temp copy
/// (db + wal) when the live file can't be opened read-only.
pub fn open_readonly(path: &Path) -> Option<Connection> {
    if !path.exists() {
        return None;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if let Ok(c) = Connection::open_with_flags(path, flags) {
        if c.query_row("select 1 from sqlite_master limit 1", [], |_| Ok(())).optional().is_ok() {
            return Some(c);
        }
    }
    let dir = std::env::temp_dir().join(format!("agentusage-{}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    let name = path.file_name()?.to_string_lossy().to_string();
    let dst = dir.join(&name);
    std::fs::copy(path, &dst).ok()?;
    for ext in ["-wal", "-shm", "-journal"] {
        let src = PathBuf::from(format!("{}{ext}", path.display()));
        if src.exists() {
            let _ = std::fs::copy(&src, dir.join(format!("{name}{ext}")));
        }
    }
    Connection::open_with_flags(&dst, flags).ok()
}

pub fn read_item(db: &Path, key: &str) -> Option<String> {
    let c = open_readonly(db)?;
    let v: Option<Vec<u8>> = c
        .query_row("select value from ItemTable where key = ?1", [key], |r| {
            r.get::<_, Vec<u8>>(0).or_else(|_| r.get::<_, String>(0).map(String::into_bytes))
        })
        .optional()
        .ok()
        .flatten();
    v.map(decode_blob).filter(|s| !s.is_empty())
}

fn decode_blob(b: Vec<u8>) -> String {
    if b.len() >= 2 && b.len().is_multiple_of(2) && b.iter().skip(1).step_by(2).all(|x| *x == 0) {
        let u: Vec<u16> = b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8_lossy(&b).into_owned()
}
