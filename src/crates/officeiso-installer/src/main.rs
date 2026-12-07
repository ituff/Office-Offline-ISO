//! OfficeInstaller: the on-disc installer entry point.
//!
//! Start-up flow (DESIGN 9.1):
//! 1. The embedded manifest requests elevation; UAC prompts before `main`.
//! 2. The 32-bit build hands over to OfficeInstaller64.exe on 64-bit
//!    Windows (R2) and exits; the child inherits the elevated token.
//! 3. Read and validate `manifest.xml` from the executable directory.
//! 4. Initialize the run log under `%TEMP%\OfficeIsoInstaller\`.
//! 5. Run environment detection, then open the wizard window.

#![windows_subsystem = "windows"]

mod activate;
mod detect;
mod handover;
mod install;
mod log;
mod wizard;

use officeiso_core::manifest::{self, ManifestError};
use officeiso_winui::strings;
use std::path::PathBuf;

fn main() {
    if std::env::args().any(|arg| arg == "--selftest") {
        std::process::exit(selftest());
    }
    if std::env::args().any(|arg| arg == "--autoinstall") {
        std::process::exit(autoinstall());
    }

    // R2: on a 64-bit OS the 32-bit build relaunches the 64-bit sibling.
    // The 64-bit build skips this entirely (compile-time).
    #[cfg(target_arch = "x86")]
    {
        if handover::handover_to_64bit() {
            return;
        }
    }

    let exit_code = match run() {
        Ok(()) => 0,
        Err(reason) => {
            log::line(&format!("startup failed: {reason}"));
            let title = "Office Installer";
            officeiso_winui::show_error_dialog(title, &reason);
            1
        }
    };
    std::process::exit(exit_code);
}

/// `--selftest` (development/QA): runs start-up, detection and install-plan
/// generation without showing a window, printing what it found. Used by the
/// VM smoke tests where UI automation is unavailable.
fn selftest() -> i32 {
    let exe_dir = match std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
    {
        Some(dir) => dir,
        None => {
            eprintln!("selftest: cannot determine executable directory");
            return 1;
        }
    };
    std::env::set_current_dir(&exe_dir).ok();
    let xml = match std::fs::read_to_string(exe_dir.join("manifest.xml")) {
        Ok(xml) => xml,
        Err(_) => {
            eprintln!("selftest: manifest.xml missing in {}", exe_dir.display());
            return 2;
        }
    };
    let parsed = match manifest::parse(&xml) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("selftest: manifest invalid: {error}");
            return 3;
        }
    };
    log::init();
    let environment = detect::detect();
    println!(
        "selftest: ltsc={} channel={} build={} archs={:?} langs={} products={}",
        parsed.office.ltsc_year,
        parsed.office.channel,
        parsed.office.build,
        parsed
            .office
            .architectures
            .iter()
            .map(|a| a.id())
            .collect::<Vec<_>>(),
        parsed.office.languages.len(),
        parsed.office.products.len()
    );
    println!(
        "selftest: os={:?} wow64={} installed={:?} msi={} running={:?} ospp={:?}",
        environment.os_architecture,
        environment.is_wow64,
        environment
            .installed
            .as_ref()
            .map(|o| o.product_ids.clone()),
        environment.msi_office,
        environment.running_office_processes,
        environment.ospp_path
    );
    // Plan generation with every manifest default preselected.
    let selected: Vec<String> = parsed
        .office
        .products
        .iter()
        .filter(|p| p.default_selected)
        .map(|p| p.id.clone())
        .collect();
    let components: Vec<(String, Vec<String>)> = parsed
        .office
        .products
        .iter()
        .filter(|p| p.default_selected && !p.components.is_empty())
        .map(|p| {
            (
                p.id.clone(),
                p.components
                    .iter()
                    .filter(|c| c.default_installed)
                    .map(|c| c.id.clone())
                    .collect(),
            )
        })
        .collect();
    let primary = parsed
        .office
        .languages
        .first()
        .map(|l| l.tag.clone())
        .unwrap_or_else(|| "en-us".into());
    let request = install::build_request(
        &parsed,
        &exe_dir.to_string_lossy(),
        &selected,
        &components,
        &primary,
        &[],
        parsed
            .office
            .architectures
            .first()
            .copied()
            .unwrap_or(officeiso_core::manifest::Architecture::X64),
        false,
        false,
    );
    match install::write_config(&request) {
        Ok(path) => println!("selftest: install config written to {}", path.display()),
        Err(error) => {
            eprintln!("selftest: config write failed: {error}");
            return 4;
        }
    }
    println!("selftest: OK");
    0
}

fn run() -> Result<(), String> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
        .ok_or_else(|| "cannot determine the executable directory".to_string())?;
    let manifest_path = exe_dir.join("manifest.xml");

    let xml = std::fs::read_to_string(&manifest_path).map_err(|_| {
        strings::MANIFEST_MISSING
            .get(current_language())
            .to_string()
    })?;

    let parsed = match manifest::parse(&xml) {
        Ok(parsed) => parsed,
        Err(ManifestError::UnsupportedSchema { .. }) => {
            return Err(strings::MANIFEST_TOO_NEW
                .get(current_language())
                .to_string());
        }
        Err(error) => {
            return Err(format!(
                "{}\n\n{error}",
                strings::MANIFEST_DAMAGED.get(current_language())
            ));
        }
    };

    // Working directory = disc root (setup.exe lives there).
    std::env::set_current_dir(&exe_dir).ok();

    log::init();
    log::line(&format!(
        "manifest ok: ltsc={} channel={} build={} archs={:?} langs={} products={}",
        parsed.office.ltsc_year,
        parsed.office.channel,
        parsed.office.build,
        parsed
            .office
            .architectures
            .iter()
            .map(|a| a.id())
            .collect::<Vec<_>>(),
        parsed.office.languages.len(),
        parsed.office.products.len(),
    ));

    // Environment detection (DESIGN 9.2); results drive wizard defaults.
    let environment = detect::detect();
    log::line(&format!(
        "detect: os={:?} wow64={} installed={} msi={} running={:?} free_bytes={}",
        environment.os_architecture,
        environment.is_wow64,
        environment
            .installed
            .as_ref()
            .map(|i| i.product_ids.join(","))
            .unwrap_or_default(),
        environment.msi_office,
        environment.running_office_processes,
        environment.system_drive_free_bytes,
    ));

    wizard::open(parsed, environment, current_language());
    Ok(())
}

/// System UI language (DESIGN 9.4), from the Win32 primary-language id;
/// `OFFICEISO_UI_LANG` overrides it for tests.
fn current_language() -> officeiso_core::UiLanguage {
    if let Ok(tag) = std::env::var("OFFICEISO_UI_LANG") {
        return officeiso_winui::strings::ui_language_from_system_tag(&tag);
    }
    officeiso_winui::sysinfo::system_ui_language()
}

/// `--autoinstall` (development/QA): runs the real install pipeline with the
/// manifest defaults and no window. Used by the VM smoke test where UIA is
/// unavailable; the wizard itself is verified separately.
fn autoinstall() -> i32 {
    let exe_dir = match std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
    {
        Some(dir) => dir,
        None => return 1,
    };
    std::env::set_current_dir(&exe_dir).ok();
    let xml = match std::fs::read_to_string(exe_dir.join("manifest.xml")) {
        Ok(xml) => xml,
        Err(_) => {
            eprintln!("autoinstall: manifest.xml missing");
            return 2;
        }
    };
    let parsed = match manifest::parse(&xml) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("autoinstall: manifest invalid: {error}");
            return 3;
        }
    };
    log::init();
    let installed = sysinfo_lite();
    let selected: Vec<String> = parsed
        .office
        .products
        .iter()
        .filter(|p| p.default_selected)
        .map(|p| p.id.clone())
        .collect();
    let components: Vec<(String, Vec<String>)> = parsed
        .office
        .products
        .iter()
        .filter(|p| p.default_selected && !p.components.is_empty())
        .map(|p| {
            (
                p.id.clone(),
                p.components
                    .iter()
                    .filter(|c| c.default_installed)
                    .map(|c| c.id.clone())
                    .collect(),
            )
        })
        .collect();
    let primary = parsed
        .office
        .languages
        .iter()
        .find(|l| l.tag.starts_with(&installed))
        .map(|l| l.tag.clone())
        .or_else(|| parsed.office.languages.first().map(|l| l.tag.clone()))
        .unwrap_or_else(|| "en-us".into());
    let architecture = parsed
        .office
        .architectures
        .first()
        .copied()
        .unwrap_or(officeiso_core::manifest::Architecture::X64);
    let request = install::build_request(
        &parsed,
        &exe_dir.to_string_lossy(),
        &selected,
        &components,
        &primary,
        &[],
        architecture,
        false,
        false,
    );
    let config = match install::write_config(&request) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("autoinstall: config write failed: {error}");
            return 4;
        }
    };
    let code = install::execute(&request, &config);
    println!("autoinstall: setup exit code {code}");
    if code == 0 { 0 } else { 5 }
}

/// Language prefix of the system UI language ("zh", "ja", ...).
fn sysinfo_lite() -> String {
    use officeiso_core::UiLanguage;
    match officeiso_winui::sysinfo::system_ui_language() {
        UiLanguage::Zh => "zh".to_string(),
        UiLanguage::Ja => "ja".to_string(),
        UiLanguage::En => "en".to_string(),
    }
}
