//! Embeds the two installer binaries, the icon, the QR code and the license
//! text into the builder executable.
//!
//! The installer binaries are built first by `build.ps1`, which passes their
//! directory in `OFFICEISO_INSTALLER_DIR`. When the variable is absent
//! (plain `cargo build` in the IDE), 8-byte placeholder files are embedded
//! so the workspace still compiles; `main` refuses to run in that state.
//! Resource compilation (manifest/icon/version) works like the installer.

use std::path::Path;
use std::{env, fs};

const INSTALLERS: [&str; 2] = ["OfficeInstaller.exe", "OfficeInstaller64.exe"];

fn main() {
    println!("cargo:rerun-if-env-changed=OFFICEISO_INSTALLER_DIR");
    println!("cargo:rerun-if-changed=resources/app.manifest");
    println!("cargo:rerun-if-changed=../../assets/Office.ico");
    println!("cargo:rerun-if-changed=../../assets/qr.jpg");
    println!("cargo:rerun-if-changed=../../../LICENSE");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
    let out = Path::new(&out_dir);

    // Embedded payload files.
    let installer_dir = env::var_os("OFFICEISO_INSTALLER_DIR");
    for name in INSTALLERS {
        let target = out.join(name);
        match &installer_dir {
            Some(dir) => {
                let source = Path::new(dir).join(name);
                if !source.exists() {
                    panic!(
                        "OFFICEISO_INSTALLER_DIR does not contain {name}: {}",
                        source.display()
                    );
                }
                fs::copy(&source, &target).expect("copy installer binary");
            }
            None => {
                fs::write(&target, b"placeholder").expect("write installer placeholder");
            }
        }
    }
    for (source_rel, name) in [
        ("../../assets/qr.jpg", "qr.jpg"),
        ("../../../LICENSE", "LICENSE.txt"),
        ("../../assets/Office.ico", "Office.ico"),
    ] {
        fs::copy(source_rel, out.join(name)).expect("copy embedded asset");
    }

    // Resource embedding, same scheme as the installer crate.
    let manifest = fs::read_to_string("resources/app.manifest").expect("read app.manifest");
    let manifest_path = out.join("app.manifest");
    fs::write(&manifest_path, manifest).expect("write manifest copy");
    let icon_path = out.join("Office.ico");
    let version = env::var("CARGO_PKG_VERSION").expect("package version");
    // rc.exe treats backslashes as escapes; forward slashes in the .rc file.
    let icon_in_rc = icon_path.display().to_string().replace('\\', "/");
    let manifest_in_rc = manifest_path.display().to_string().replace('\\', "/");
    let rc = version_rc(&version, &icon_in_rc, &manifest_in_rc);
    let rc_path = out.join("app.rc");
    fs::write(&rc_path, rc).expect("write app.rc");
    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_required()
        .expect("compile resources");
}

fn version_rc(version: &str, icon_path: &str, manifest_path: &str) -> String {
    // CARGO_PKG_VERSION may carry a prerelease suffix (e.g. 1.0.0-beta.1);
    // VERSIONINFO numeric fields must stay plain integers.
    let numeric_part = version.split(['-', '+']).next().unwrap_or(version);
    let numeric: Vec<&str> = numeric_part.split('.').collect();
    let v = |i: usize| numeric.get(i).copied().unwrap_or("0").to_string();
    format!(
        r#"#include <windows.h>

// RT_MANIFEST (24), id 1: elevation, comctl32 v6 and PerMonitorV2.
1 24 "{manifest}"
1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {maj},{min},{patch},0
PRODUCTVERSION {maj},{min},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "Office-Offline-ISO project"
            VALUE "FileDescription", "Office LTSC offline ISO builder"
            VALUE "FileVersion", "{version}.0"
            VALUE "InternalName", "OfficeIsoBuilder"
            VALUE "LegalCopyright", "GPL-3.0-or-later"
            VALUE "OriginalFilename", "OfficeIsoBuilder.exe"
            VALUE "ProductName", "Office Offline ISO"
            VALUE "ProductVersion", "{version}.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 0x04B0
    END
END
"#,
        icon = icon_path,
        manifest = manifest_path,
        maj = v(0),
        min = v(1),
        patch = v(2),
        version = version,
    )
}
