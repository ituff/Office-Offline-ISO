//! System information with explicit WOW64 handling (DESIGN 5 R3).
//!
//! The 32-bit installer build runs under WOW64 on 64-bit Windows: registry
//! reads would silently land in the 32-bit view and file-system calls are
//! redirected. Everything in this module makes the redirection explicit so
//! the installer sees what a 64-bit process would see.

use std::path::Path;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW,
};
use windows::Win32::System::SystemInformation::{
    GetNativeSystemInfo, IMAGE_FILE_MACHINE, PROCESSOR_ARCHITECTURE,
};
use windows::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
use windows::core::PCWSTR;

/// The CPU / OS architecture of the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsArchitecture {
    X64,
    X86,
    Arm64,
    Unknown,
}

/// The machine's CPU architecture (`GetNativeSystemInfo`).
pub fn os_architecture() -> OsArchitecture {
    unsafe {
        let mut info = std::mem::zeroed();
        GetNativeSystemInfo(&mut info);
        let arch = info.Anonymous.Anonymous.wProcessorArchitecture;
        match arch {
            PROCESSOR_ARCHITECTURE(9) => OsArchitecture::X64, // AMD64
            PROCESSOR_ARCHITECTURE(6) => OsArchitecture::Arm64, // ARM64
            PROCESSOR_ARCHITECTURE(0) => OsArchitecture::X86, // INTEL
            _ => OsArchitecture::Unknown,
        }
    }
}

/// Whether the current process is 32-bit on a 64-bit OS (R2 handover check).
pub fn is_wow64_process() -> bool {
    unsafe {
        let process = GetCurrentProcess();
        let mut process_machine = IMAGE_FILE_MACHINE(0);
        let ok = IsWow64Process2(process, &mut process_machine, None).is_ok();
        // IMAGE_FILE_MACHINE_UNKNOWN (0) when the process is not WOW64.
        ok && process_machine.0 != 0
    }
}

/// Reads a REG_SZ from the 64-bit registry view, whatever the process
/// bitness. Returns `None` when the path or value does not exist.
///
/// `unsafe` invariant: the key path and value name are NUL-terminated
/// UTF-16 buffers alive for the duration of the call; the API writes only
/// into `buffer`.
pub fn registry_string_64(subkey: &str, value: &str) -> Option<String> {
    let subkey_utf16: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let value_utf16: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buffer = [0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey_utf16.as_ptr()),
            PCWSTR(value_utf16.as_ptr()),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            None,
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1); // drop trailing NUL
    Some(String::from_utf16_lossy(&buffer[..len]))
}

/// The Click-to-Run configuration key every C2R Office writes.
pub const CTR_CONFIGURATION_KEY: &str = r"SOFTWARE\Microsoft\Office\ClickToRun\Configuration";

/// Installed C2R Office facts, read from the 64-bit view (DESIGN 9.2).
#[derive(Clone, Debug, Default)]
pub struct InstalledOffice {
    /// `ProductReleaseIds`, e.g. `ProPlus2024Volume,VisioPro2024Volume`.
    pub product_ids: Option<String>,
    /// `Platform`, `x64` or `x86`.
    pub platform: Option<String>,
    /// `VersionToReport`, e.g. `16.0.17932.20910`.
    pub version: Option<String>,
}

pub fn installed_click_to_run_office() -> InstalledOffice {
    InstalledOffice {
        product_ids: registry_string_64(CTR_CONFIGURATION_KEY, "ProductReleaseIds"),
        platform: registry_string_64(CTR_CONFIGURATION_KEY, "Platform"),
        version: registry_string_64(CTR_CONFIGURATION_KEY, "VersionToReport"),
    }
}

/// `C:\Windows\Sysnative`: only visible to a 32-bit process on 64-bit
/// Windows; spells paths under the real System32 so 64-bit tools are found
/// instead of their 32-bit counterparts.
pub fn sysnative_dir() -> Option<String> {
    let windows_dir = std::env::var("SystemRoot").ok().filter(|s| !s.is_empty())?;
    let candidate = format!("{windows_dir}\\Sysnative");
    if std::path::Path::new(&candidate).is_dir() {
        Some(candidate)
    } else {
        None
    }
}

/// `C:\Program Files` regardless of process bitness (`ProgramW6432` is set
/// for 32-bit processes on 64-bit Windows).
pub fn program_files_dir() -> String {
    std::env::var("ProgramW6432")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("ProgramFiles").ok())
        .unwrap_or_else(|| "C:\\Program Files".to_string())
}

/// `C:\Program Files (x86)` for 32-bit Office on 64-bit Windows.
pub fn program_files_x86_dir() -> Option<String> {
    std::env::var("ProgramFiles(x86)")
        .ok()
        .filter(|s| !s.is_empty())
}

/// Locates ospp.vbs for the Office bitness installed on this machine.
/// Probe order (2026-12-07 measured): root-less Office16 first, then the
/// root\Office16 variant, for both Program Files roots (DESIGN 9.8).
pub fn locate_ospp_vbs() -> Option<String> {
    let mut candidates = Vec::new();
    for program_root in [
        program_files_dir(),
        program_files_x86_dir().unwrap_or_default(),
    ] {
        if program_root.is_empty() {
            continue;
        }
        candidates.push(format!(
            "{program_root}\\Microsoft Office\\Office16\\ospp.vbs"
        ));
        candidates.push(format!(
            "{program_root}\\Microsoft Office\\root\\Office16\\ospp.vbs"
        ));
    }
    candidates
        .into_iter()
        .find(|path| Path::new(path).is_file())
}

/// Free bytes on a drive via GetDiskFreeSpaceExW (`drive` like `C:`).
///
/// `unsafe` invariant: the UTF-16 path buffer lives across the call; the
/// API only writes into the three local u64 cells.
pub fn disk_free_bytes(drive: &str) -> u64 {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::PCWSTR;
    let mut utf16: Vec<u16> = drive.encode_utf16().chain(std::iter::once(0)).collect();
    let mut free_to_caller = 0u64;
    let mut total = 0u64;
    let mut free_total = 0u64;
    unsafe {
        let ok = GetDiskFreeSpaceExW(
            PCWSTR(utf16.as_mut_ptr()),
            Some(&mut free_to_caller),
            Some(&mut total),
            Some(&mut free_total),
        );
        if ok.is_ok() { free_to_caller } else { 0 }
    }
}

/// The system's default UI language as the installer's UI language
/// (DESIGN 9.4): the primary LANGID selects the language, the sublanguage
/// distinguishes Simplified from Traditional Chinese. Uses the Win32 API, not
/// environment variables, so it is right inside an elevated process launched
/// by a task.
pub fn system_ui_language() -> officeiso_core::UiLanguage {
    let langid = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    language_from_langid(langid)
}

/// Maps a Windows LANGID (`0x0404` = zh-TW) to a UI language.
fn language_from_langid(langid: u16) -> officeiso_core::UiLanguage {
    use officeiso_core::UiLanguage;
    let primary = langid & 0x03FF;
    let sublanguage = (langid >> 10) & 0x003F;
    match primary {
        // LANG_CHINESE: 1 Taiwan, 3 Hong Kong, 5 Macao use Traditional script.
        0x04 if matches!(sublanguage, 0x01 | 0x03 | 0x05) => UiLanguage::ZhTw,
        0x04 => UiLanguage::Zh,
        0x11 => UiLanguage::Ja, // LANG_JAPANESE
        0x12 => UiLanguage::Ko, // LANG_KOREAN
        0x07 => UiLanguage::De, // LANG_GERMAN
        0x0C => UiLanguage::Fr, // LANG_FRENCH
        0x0A => UiLanguage::Es, // LANG_SPANISH
        0x16 => UiLanguage::Pt, // LANG_PORTUGUESE
        0x19 => UiLanguage::Ru, // LANG_RUSSIAN
        0x10 => UiLanguage::It, // LANG_ITALIAN
        _ => UiLanguage::En,
    }
}

/// Reads the `FileVersion` resource of an executable, formatted as
/// `major.minor.build.revision`.
///
/// `unsafe` invariant: the UTF-16 path is NUL-terminated and alive for the
/// calls; the version buffer is allocated to the size the API reported.
pub fn file_version(path: &Path) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::core::PCWSTR;
    let utf16: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut handle = 0u32;
        let size = GetFileVersionInfoSizeW(PCWSTR(utf16.as_ptr()), Some(&mut handle));
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0u8; size as usize];
        GetFileVersionInfoW(
            PCWSTR(utf16.as_ptr()),
            Some(0),
            size,
            buffer.as_mut_ptr() as *mut core::ffi::c_void,
        )
        .ok()?;
        let mut value: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let query: Vec<u16> = "\\\0".encode_utf16().collect();
        if !VerQueryValueW(
            buffer.as_ptr() as *const core::ffi::c_void,
            PCWSTR(query.as_ptr()),
            &mut value,
            &mut len,
        )
        .as_bool()
        {
            return None;
        }
        // VS_FIXEDFILEINFO: dwSignature, dwStrucVersion, dwFileVersionMS/LS.
        let ms = *((value as *const u32).add(2));
        let ls = *((value as *const u32).add(3));
        Some(format!(
            "{}.{}.{}.{}",
            ms >> 16,
            ms & 0xFFFF,
            ls >> 16,
            ls & 0xFFFF
        ))
    }
}

/// Free bytes on the volume that holds `path` (the drive root is derived
/// from the path prefix; relative paths fall back to the current drive).
pub fn disk_free_for_path(path: &Path) -> u64 {
    let text = path.to_string_lossy();
    let drive = text
        .get(0..2)
        .filter(|prefix| prefix.ends_with(':'))
        .map(str::to_string)
        .unwrap_or_else(|| {
            std::env::current_dir()
                .map(|dir| dir.to_string_lossy().get(0..2).unwrap_or("C:").to_string())
                .unwrap_or_else(|_| "C:".to_string())
        });
    disk_free_bytes(&format!("{drive}\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn architecture_is_reported() {
        let arch = os_architecture();
        assert!(matches!(
            arch,
            OsArchitecture::X64 | OsArchitecture::X86 | OsArchitecture::Arm64
        ));
    }

    #[test]
    fn registry_probe_roundtrip_on_self() {
        // Reading a well-known value validates the call path; every Windows
        // has this one.
        let value = registry_string_64(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "ProductName",
        );
        assert!(value.is_some(), "ProductName must exist in the 64-bit view");
        assert!(!value.unwrap().is_empty());
        let missing = registry_string_64(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "NoSuchValue_123",
        );
        assert!(missing.is_none());
    }

    #[test]
    fn program_files_dirs_are_absolute() {
        assert!(program_files_dir().contains(":\\"));
        if let Some(x86) = program_files_x86_dir() {
            assert!(x86.contains("(x86)"));
        }
    }

    #[test]
    fn langid_maps_to_ui_language() {
        use officeiso_core::UiLanguage;
        assert_eq!(language_from_langid(0x0804), UiLanguage::Zh); // zh-CN
        assert_eq!(language_from_langid(0x0404), UiLanguage::ZhTw); // zh-TW
        assert_eq!(language_from_langid(0x0C04), UiLanguage::ZhTw); // zh-HK
        assert_eq!(language_from_langid(0x0411), UiLanguage::Ja);
        assert_eq!(language_from_langid(0x0412), UiLanguage::Ko);
        assert_eq!(language_from_langid(0x0407), UiLanguage::De);
        assert_eq!(language_from_langid(0x040C), UiLanguage::Fr);
        assert_eq!(language_from_langid(0x0C0A), UiLanguage::Es); // es-ES modern sort
        assert_eq!(language_from_langid(0x0416), UiLanguage::Pt); // pt-BR
        assert_eq!(language_from_langid(0x0419), UiLanguage::Ru);
        assert_eq!(language_from_langid(0x0410), UiLanguage::It);
        assert_eq!(language_from_langid(0x0409), UiLanguage::En);
        assert_eq!(language_from_langid(0x0415), UiLanguage::En); // Polish: not translated
    }
}
