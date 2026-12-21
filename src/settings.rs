//! Persistent settings, recent files, autosave / crash recovery, and safe file writing.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub recent: Vec<PathBuf>,
    pub grid: f64,
    pub snap_grid: bool,
    pub snap_vertex: bool,
    pub show_grid: bool,
    pub scroll_zooms: bool,
    pub show_rulers: bool,
    pub show_wf: bool,
    pub wf_size: f64,
    pub wf_origin: (f64, f64),
    pub autosave_secs: u64,
    pub trace_tol: f32,
    pub trace_simplify: f64,
    /// "dark" (default), "light" or "system"
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            recent: vec![],
            grid: 1.0,
            snap_grid: true,
            snap_vertex: true,
            show_grid: true,
            scroll_zooms: false,
            show_rulers: true,
            show_wf: false,
            wf_size: 100.0,
            wf_origin: (0.0, 0.0),
            autosave_secs: 120,
            trace_tol: 25.0,
            trace_simplify: 2.0,
            theme: "dark".into(),
        }
    }
}

/// Where settings and autosaves live:
/// macOS `~/Library/Application Support/MaskLab`, Windows `%APPDATA%\MaskLab`,
/// Linux `~/.config/masklab` (or `$XDG_CONFIG_HOME/masklab`).
pub fn config_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(target_os = "macos")]
    let d = home.join("Library/Application Support/MaskLab");
    #[cfg(target_os = "windows")]
    let d = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home.join("AppData").join("Roaming")).join("MaskLab");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let d = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("masklab");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(config_dir().join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = write_atomic(&config_dir().join("settings.json"), t.as_bytes(), false);
        }
    }
    pub fn add_recent(&mut self, p: &Path) {
        let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        self.recent.retain(|r| *r != p);
        self.recent.insert(0, p);
        self.recent.truncate(10);
    }
}

/// Write via a temporary file and rename, so a crash never leaves a half-written file.
/// With `backup`, the previous version is kept as `<name>.bak`.
pub fn write_atomic(path: &Path, data: &[u8], backup: bool) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    if backup && path.exists() {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".bak");
        let _ = std::fs::copy(path, PathBuf::from(bak));
    }
    std::fs::rename(&tmp, path)
}

pub fn autosave_path() -> PathBuf {
    config_dir().join(format!("autosave-{}.masklab", std::process::id()))
}

#[cfg(windows)]
fn pid_running(pid: u32) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {}", pid), "/NH", "/FO", "CSV"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{}\"", pid)))
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn pid_running(pid: u32) -> bool {
    std::process::Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Autosave files left behind by sessions that did not exit cleanly
/// (their process is no longer running).
pub fn orphaned_autosaves() -> Vec<(PathBuf, std::time::SystemTime)> {
    let me = std::process::id();
    let mut v = vec![];
    if let Ok(rd) = std::fs::read_dir(config_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let Some(pid) = name.strip_prefix("autosave-").and_then(|r| r.strip_suffix(".masklab")).and_then(|r| r.parse::<u32>().ok()) else {
                continue;
            };
            if pid == me || pid_running(pid) {
                continue;
            }
            if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                v.push((p, m));
            }
        }
    }
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_write_with_backup() {
        let d = std::env::temp_dir().join(format!("masklab_test_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.txt");
        write_atomic(&f, b"one", true).unwrap();
        write_atomic(&f, b"two", true).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"two");
        assert_eq!(std::fs::read(d.join("a.txt.bak")).unwrap(), b"one");
        let _ = std::fs::remove_dir_all(&d);
    }
}
