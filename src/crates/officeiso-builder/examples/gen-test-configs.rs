//! Generates the Phase-0 spike install configurations (tasks 0.1/0.2/0.5)
//! through the real config generator (dogfooding task 1.4).
//!
//!   cargo run -p officeiso-builder --release --example gen-test-configs -- <out-dir>

use officeiso_core::manifest::Architecture;
use officeiso_core::odt_config::{InstallInput, InstallProduct};

fn product(id: &str, languages: &[&str], exclude: &[&str], unsupported: &[&str]) -> InstallProduct {
    InstallProduct {
        id: id.to_string(),
        exclude_app_ids: exclude.iter().map(|s| s.to_string()).collect(),
        languages: languages.iter().map(|s| s.to_string()).collect(),
        unsupported_languages: unsupported.iter().map(|s| s.to_string()).collect(),
    }
}

fn write(path: &std::path::Path, xml: &str) {
    std::fs::write(path, xml).expect("write config");
    println!("wrote {}", path.display());
}

fn main() {
    let out = std::env::args().nth(1).expect("out dir");
    let out = std::path::Path::new(&out);
    std::fs::create_dir_all(out).expect("create out dir");
    const BUILD: &str = "16.0.17932.21140";
    const CHANNEL: &str = "PerpetualVL2024";

    // Task 0.1 config A: x64 edition only.
    let a = InstallInput {
        architecture: Architecture::X64,
        channel: CHANNEL,
        version: BUILD,
        source_path: "D:\\",
        products: &[product(
            "ProPlus2024Volume",
            &["zh-cn", "en-us"],
            &["Lync"],
            &[],
        )],
        remove_msi: false,
        force_app_shutdown: false,
    };
    write(
        &out.join("config-01a-x64.xml"),
        &officeiso_core::odt_config::install_config_xml(&a),
    );

    // Task 0.1 config B: x86 edition only, same disc.
    let b = InstallInput {
        architecture: Architecture::X86,
        channel: CHANNEL,
        version: BUILD,
        source_path: "D:\\",
        products: &[product(
            "ProPlus2024Volume",
            &["zh-cn", "en-us"],
            &["Lync"],
            &[],
        )],
        remove_msi: false,
        force_app_shutdown: false,
    };
    write(
        &out.join("config-01b-x86.xml"),
        &officeiso_core::odt_config::install_config_xml(&b),
    );

    // Task 0.2 + 0.5: Office + Visio + Project in ONE call, zh-cn primary +
    // en-us additional, Access and Outlook excluded, Skype for Business
    // (Lync) NOT excluded to learn whether ODT installs it (R-04).
    let c = InstallInput {
        architecture: Architecture::X64,
        channel: CHANNEL,
        version: BUILD,
        source_path: "D:\\",
        products: &[
            product(
                "ProPlus2024Volume",
                &["zh-cn", "en-us"],
                &["Access", "Outlook"],
                &[],
            ),
            product(
                "VisioPro2024Volume",
                &["zh-cn"],
                &[],
                &["en-gb", "fr-ca", "es-mx"],
            ),
            product(
                "ProjectPro2024Volume",
                &["en-us"],
                &[],
                &["en-gb", "fr-ca", "es-mx"],
            ),
        ],
        remove_msi: false,
        force_app_shutdown: false,
    };
    write(
        &out.join("config-02-multi.xml"),
        &officeiso_core::odt_config::install_config_xml(&c),
    );
}
