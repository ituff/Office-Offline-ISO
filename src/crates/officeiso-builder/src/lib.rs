//! Builder library: the ISO pipeline and wizard pages live here so both the
//! binary and development examples can drive them.

pub mod pipeline;
pub mod ui;
pub mod update;
pub mod update_ui;

/// The 32-bit installer, embedded at build time (DESIGN 5: generic entry).
pub const INSTALLER_X86: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/OfficeInstaller.exe"));
/// The 64-bit installer, embedded at build time.
pub const INSTALLER_X64: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/OfficeInstaller64.exe"));
/// QR code shown on the installer About page.
pub const QR_JPG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/qr.jpg"));
/// GPL-3.0 text written to the disc root as `LICENSE.txt`.
pub const LICENSE_TXT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/LICENSE.txt"));
/// Icon written to the disc root (`autorun.inf` references it).
pub const ICON_ICO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/Office.ico"));
