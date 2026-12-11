//! Embeds the application manifest, icon and version resource.
//!
//! embed-resource must be given an `.rc` file (rc.exe refuses a bare
//! `.manifest`), so `build.rs` writes one referencing the manifest, the
//! icon and a VERSIONINFO block with absolute paths copied into OUT_DIR.

use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=resources/app.manifest");
    println!("cargo:rerun-if-changed=../../assets/Office.ico");
    println!("cargo:rerun-if-changed=../../assets/qr.jpg");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
    let out = Path::new(&out_dir);

    let manifest = fs::read_to_string("resources/app.manifest").expect("read app.manifest");
    let manifest_path = out.join("app.manifest");
    fs::write(&manifest_path, manifest).expect("write manifest copy");

    let icon_src = Path::new("../../assets/Office.ico");
    let icon_path = out.join("Office.ico");
    fs::copy(icon_src, &icon_path).expect("copy Office.ico");

    // QR code for the About page (DESIGN 9.9): embedded in the binary.
    let qr_src = Path::new("../../assets/qr.jpg");
    fs::copy(qr_src, out.join("qr.jpg")).expect("copy qr.jpg");

    let version = env::var("CARGO_PKG_VERSION").expect("package version");
    // rc.exe treats backslashes inside quoted strings as escapes, so paths
    // in the .rc file always use forward slashes.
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
            VALUE "FileDescription", "Office LTSC offline installer"
            VALUE "FileVersion", "{version}.0"
            VALUE "InternalName", "OfficeInstaller"
            VALUE "LegalCopyright", "GPL-3.0-or-later"
            VALUE "OriginalFilename", "OfficeInstaller.exe"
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
