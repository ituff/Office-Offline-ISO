//! Environment detection (DESIGN 9.2): everything the wizard needs to set
//! defaults, warn and lock options. Read-only; no registry writes.

use officeiso_winui::sysinfo::{self, OsArchitecture};

/// One detection result shown on the welcome/summary pages.
#[derive(Clone, Debug)]
pub struct Environment {
    /// CPU/OS architecture (X64, X86, Arm64).
    pub os_architecture: OsArchitecture,
    /// Whether this process is 32-bit on a 64-bit OS (WOW64).
    pub is_wow64: bool,
    /// Installed Click-to-Run Office, if any.
    pub installed: Option<InstalledOffice>,
    /// Detected MSI-era Office (suggestion for "remove old versions").
    pub msi_office: bool,
    /// Running Office processes that would block an install.
    pub running_office_processes: Vec<String>,
    /// Free bytes on the system drive (C:).
    pub system_drive_free_bytes: u64,
    /// Where ospp.vbs was found (activation section), by Office bitness.
    pub ospp_path: Option<String>,
}

/// Installed C2R facts (from the 64-bit registry view).
#[derive(Clone, Debug)]
pub struct InstalledOffice {
    pub product_ids: Vec<String>,
    /// `x64` or `x86` (locked architecture).
    pub platform: String,
    pub version: String,
}

impl InstalledOffice {
    /// The architecture forced by the installed Office (DESIGN 9.5 V5).
    pub fn architecture(&self) -> Option<officeiso_core::manifest::Architecture> {
        match self.platform.as_str() {
            "x64" => Some(officeiso_core::manifest::Architecture::X64),
            "x86" => Some(officeiso_core::manifest::Architecture::X86),
            _ => None,
        }
    }
}

/// Runs every detection. Never panics on hostile registry content.
pub fn detect() -> Environment {
    let raw = sysinfo::installed_click_to_run_office();
    let installed = raw
        .product_ids
        .filter(|ids| !ids.is_empty())
        .filter(|_| !raw.version.clone().unwrap_or_default().is_empty())
        .map(|ids| InstalledOffice {
            product_ids: ids
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect(),
            platform: raw.platform.clone().unwrap_or_else(|| "x64".to_string()),
            version: raw.version.clone().unwrap_or_default(),
        });

    Environment {
        os_architecture: sysinfo::os_architecture(),
        is_wow64: sysinfo::is_wow64_process(),
        installed,
        msi_office: detect_msi_office(),
        running_office_processes: detect_running_office(),
        system_drive_free_bytes: free_bytes("C:"),
        ospp_path: sysinfo::locate_ospp_vbs(),
    }
}

/// MSI-era Office leaves uninstall entries under the Windows Installer
/// store; a lightweight heuristic checks the classic Office root folders.
fn detect_msi_office() -> bool {
    let roots = [
        r"C:\Program Files\Microsoft Office\Office16",
        r"C:\Program Files (x86)\Microsoft Office\Office16",
        r"C:\Program Files\Microsoft Office\Office15",
        r"C:\Program Files (x86)\Microsoft Office\Office15",
    ];
    // A real C2R install also creates Office16, but under it there is no
    // WINWORD.EXE outside root\ — check for a classic Office16 layout
    // (WINWORD.EXE directly inside, not in root\Office16).
    roots.iter().any(|root| {
        std::path::Path::new(root).join("WINWORD.EXE").is_file() && !root.contains("\\root\\")
    })
}

/// Office processes that block an install (DESIGN 9.2).
fn detect_running_office() -> Vec<String> {
    const NAMES: [&str; 8] = [
        "WINWORD", "EXCEL", "POWERPNT", "OUTLOOK", "MSACCESS", "lync", "Teams", "ONENOTE",
    ];
    let mut found = Vec::new();
    for name in NAMES {
        if process_running(name) {
            found.push(name.to_string());
        }
    }
    found
}

fn process_running(name: &str) -> bool {
    // tasklist output check; no extra crate dependency.
    std::process::Command::new("tasklist")
        .arg("/FI")
        .arg(format!("IMAGENAME eq {name}.EXE"))
        .output()
        .map(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            text.to_ascii_lowercase()
                .contains(&name.to_ascii_lowercase())
        })
        .unwrap_or(false)
}

fn free_bytes(drive: &str) -> u64 {
    sysinfo::disk_free_bytes(drive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_completes_on_this_machine() {
        let env = detect();
        assert!(matches!(
            env.os_architecture,
            OsArchitecture::X64 | OsArchitecture::X86 | OsArchitecture::Arm64
        ));
        // The free-space probe returns a plain byte count (no panic on
        // tricky drives).
        let _ = env.system_drive_free_bytes;
    }

    #[test]
    fn installed_architecture_lock() {
        let installed = InstalledOffice {
            product_ids: vec!["ProPlus2024Volume".into()],
            platform: "x64".into(),
            version: "16.0.1.0".into(),
        };
        assert_eq!(
            installed.architecture(),
            Some(officeiso_core::manifest::Architecture::X64)
        );
    }
}
