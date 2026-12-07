//! 32-bit → 64-bit handover (DESIGN 5 R2).
//!
//! On a 64-bit OS, the 32-bit entry relaunches the 64-bit sibling with the
//! same command line and working directory, then exits. The child inherits
//! the elevated token, so UAC never prompts twice.
//!
//! The 64-bit build never calls into this module (compile-time gate in
//! main.rs); dead_code is silenced at module scope.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// Returns `true` when the handover was started (caller must exit
/// immediately). `false` = stay 32-bit (no sibling, or handover failed —
/// DESIGN R2 keeps the 32-bit build functional as fallback).
pub fn handover_to_64bit() -> bool {
    if officeiso_winui::sysinfo::os_architecture() != officeiso_winui::sysinfo::OsArchitecture::X64
    {
        return false; // not a 64-bit OS: nothing to hand over to
    }
    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(_) => return false,
    };
    let sibling = sibling_path(&exe);
    if !sibling.is_file() {
        return false;
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| exe.parent().unwrap().to_path_buf());
    // launch failure keeps the 32-bit build running (R2 fallback).
    Command::new(&sibling)
        .args(std::env::args_os().skip(1))
        .current_dir(&cwd)
        .status()
        .is_ok()
}

/// The 64-bit sibling sits next to this binary: `OfficeInstaller64.exe`.
fn sibling_path(exe: &Path) -> PathBuf {
    exe.parent()
        .unwrap_or(Path::new("."))
        .join("OfficeInstaller64.exe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sibling_path_next_to_binary() {
        let exe = Path::new("C:\\Program Files\\OfficeIso\\OfficeInstaller.exe");
        assert!(sibling_path(exe).ends_with("OfficeInstaller64.exe"));
    }
}
