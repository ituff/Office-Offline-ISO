//! OfficeIsoBuilder: the ISO maker entry point.
//!
//! Phase 1 scope: prove the embedding pipeline — the two installer
//! binaries, the icon, the QR code and the license text are inside this
//! executable; a `--selfcheck` flag verifies and reports them. The nine
//! page wizard, ODT handling and packaging arrive in phase 3.

#![windows_subsystem = "windows"]

use officeiso_builder::{INSTALLER_X64, INSTALLER_X86, LICENSE_TXT, QR_JPG};
use officeiso_core::manifest::{self, Architecture};

fn main() {
    // Console output only in selfcheck mode; the GUI shell replaces this in
    // phase 3. `windows_subsystem = "windows"` hides the console, so in
    // normal runs nothing is printed (same as release behaviour).
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "--apply-update" {
        std::process::exit(officeiso_builder::update::apply_update(
            std::path::Path::new(&args[2]),
            std::path::Path::new(&args[3]),
        ));
    }
    if args.len() == 2 && args[1] == "--selfcheck" {
        std::process::exit(selfcheck());
    }
    // Phase 3: the builder wizard (selfcheck stays the CI path).
    let language = std::env::var("OFFICEISO_UI_LANG")
        .ok()
        .map(|tag| officeiso_winui::strings::ui_language_from_system_tag(&tag))
        .unwrap_or_else(officeiso_winui::sysinfo::system_ui_language);
    officeiso_builder::ui::open(language);
}

/// Verifies the embedded payload and exercises the core modules end to end
/// (catalog -> manifest -> configs), writing a summary the build script can
/// check.
fn selfcheck() -> i32 {
    // Embedded installers must be real binaries, not placeholders.
    for (name, bytes) in [
        ("OfficeInstaller.exe", INSTALLER_X86),
        ("OfficeInstaller64.exe", INSTALLER_X64),
    ] {
        if bytes.len() < 1024 {
            eprintln!(
                "selfcheck: {name} placeholder ({} B); build via build.ps1",
                bytes.len()
            );
            return 1;
        }
        // PE files start with "MZ".
        if !bytes.starts_with(b"MZ") {
            eprintln!("selfcheck: {name} is not a PE file");
            return 1;
        }
        println!("selfcheck: {name} embedded, {} B", bytes.len());
    }
    if !QR_JPG.starts_with(&[0xFF, 0xD8]) {
        eprintln!("selfcheck: qr.jpg is not a JPEG");
        return 1;
    }
    if !LICENSE_TXT.starts_with(b"                    GNU GENERAL PUBLIC LICENSE") {
        eprintln!("selfcheck: LICENSE.txt does not look like the GPL-3.0 text");
        return 1;
    }
    println!(
        "selfcheck: qr.jpg {} B, LICENSE.txt {} B",
        QR_JPG.len(),
        LICENSE_TXT.len()
    );

    // Catalog sanity through a real manifest round trip for every year.
    for year in [2024u16, 2021, 2019] {
        let component_lists: Vec<Vec<(String, bool, officeiso_core::LocalizedText)>> =
            officeiso_core::catalog::products_for_year(year)
                .iter()
                .map(|product| {
                    product
                        .components
                        .iter()
                        .map(|component| {
                            (
                                component.id.to_string(),
                                component.default_installed,
                                component.name,
                            )
                        })
                        .collect()
                })
                .collect();
        let unsupported_list = unsupported();
        let products: Vec<officeiso_core::manifest::ProductInput> =
            officeiso_core::catalog::products_for_year(year)
                .iter()
                .zip(&component_lists)
                .map(
                    |(product, components)| officeiso_core::manifest::ProductInput {
                        id: product.id,
                        gvlk: Some(product.gvlk),
                        default_selected: product.default_selected,
                        names: product.name,
                        components,
                        unsupported_languages: &unsupported_list,
                    },
                )
                .collect();
        let languages: Vec<(String, officeiso_core::LocalizedText)> = ["zh-cn", "en-us", "ja-jp"]
            .iter()
            .map(|tag| {
                let lang = officeiso_core::catalog::languages::LANGUAGES
                    .iter()
                    .find(|l| l.tag == *tag)
                    .expect("core languages");
                (lang.tag.to_string(), lang.name)
            })
            .collect();
        let archs = [Architecture::X64];
        let input = manifest::ManifestInput {
            tool: "OfficeIsoBuilder",
            tool_version: env!("CARGO_PKG_VERSION"),
            built_at: "2026-12-04T00:00:00+00:00",
            ltsc_year: year,
            channel: officeiso_core::catalog::version_by_year(year)
                .expect("version")
                .channel,
            build: "16.0.17932.21140",
            source: ".",
            odt_version: "16.0.20527.20150",
            architectures: &archs,
            languages: &languages,
            products: &products,
        };
        let xml = manifest::generate(&input);
        let parsed = match manifest::parse(&xml) {
            Ok(parsed) => parsed,
            Err(error) => {
                eprintln!("selfcheck: year {year} manifest round trip failed: {error}");
                return 1;
            }
        };
        println!(
            "selfcheck: year {} manifest ok ({} products, {} languages)",
            year,
            parsed.office.products.len(),
            parsed.office.languages.len()
        );
    }

    // ODT config generation sanity.
    let products = vec!["ProPlus2024Volume".to_string()];
    let languages = vec![
        "zh-cn".to_string(),
        "en-us".to_string(),
        "ja-jp".to_string(),
    ];
    let download = officeiso_core::odt_config::DownloadInput {
        architecture: Architecture::X64,
        channel: "PerpetualVL2024",
        version: Some("16.0.17932.21140"),
        source_path: r"C:\cache\x64",
        product_ids: &products,
        languages: &languages,
    };
    let xml = officeiso_core::odt_config::download_config_xml(&download);
    assert!(xml.contains("OfficeClientEdition=\"64\""));
    println!("selfcheck: ODT download config generated ({} B)", xml.len());

    println!("selfcheck: OK");
    0
}

fn unsupported() -> Vec<String> {
    officeiso_core::catalog::VISIO_PROJECT_UNSUPPORTED_LANGS
        .iter()
        .map(|tag| tag.to_string())
        .collect()
}
