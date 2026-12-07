//! Installer log: `%TEMP%\OfficeIsoInstaller\<run>\installer.log` (DESIGN 9.1,
//! 9.11). The disc is read-only, so all writes go to the temp directory.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOG: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Initializes the run directory and opens the log file.
pub fn init() -> PathBuf {
    let mut guard = LOG.lock().expect("log mutex");
    if let Some(existing) = guard.as_ref() {
        return existing.clone();
    }
    let stamp = chrono_stamp();
    let dir = std::env::temp_dir()
        .join("OfficeIsoInstaller")
        .join(stamp.clone());
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("installer.log");
    let _ = append(&path, &format!("installer log started {stamp}\r\n"));
    *guard = Some(path.clone());
    path
}

/// Appends one line; failures are swallowed (logging must never crash the app).
pub fn line(message: &str) {
    let guard = LOG.lock().expect("log mutex");
    if let Some(path) = guard.as_ref() {
        let _ = append(path, &format!("{message}\r\n"));
    }
}

/// The run directory (for configs and outputs), created on demand.
pub fn run_dir() -> PathBuf {
    let path = init();
    path.parent()
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

fn append(path: &PathBuf, text: &str) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(text.as_bytes())
}

/// Compact timestamp for directory names (no colons: FAT-safe).
fn chrono_stamp() -> String {
    // No chrono dependency; use the local time via std::time + manual UTC math
    // would drift. Instead reuse the process start wall clock loosely: seconds
    // since epoch are enough to make run directories unique.
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("run-{seconds}")
}

/// Returns the log text accumulated so far (tests).
pub fn path() -> PathBuf {
    init()
}

#[cfg(test)]
mod tests {
    #[test]
    fn log_writes_lines() {
        // init() must run first: line() only appends once the log is open.
        let path = super::init();
        super::line("first entry");
        super::line("second entry");
        let content = std::fs::read_to_string(&path).expect("read log");
        assert!(content.contains("first entry"));
        assert!(content.contains("second entry"));
        assert!(content.contains("installer log started"));
    }
}
