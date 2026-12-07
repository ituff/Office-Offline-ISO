//! Writes a `manifest.xml` for a disc staging directory (development tool).
//!
//!   cargo run -p officeiso-builder --release --example gen-manifest -- \
//!     <out-dir> <ltsc-year> <build> <archs e.g. x64,x86> <langs e.g. zh-cn,en-us,ja-jp>

use officeiso_core::catalog;
use officeiso_core::manifest::{self, Architecture};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 5 {
        eprintln!("usage: gen-manifest <out-dir> <ltsc-year> <build> <x64,x86> <langs>");
        std::process::exit(2);
    }
    let out_dir = std::path::Path::new(&args[0]);
    let year: u16 = args[1].parse().expect("ltsc year");
    let build = &args[2];
    let archs: Vec<Architecture> = args[3]
        .split(',')
        .map(|id| Architecture::from_id(id.trim()).expect("arch id"))
        .collect();
    let lang_tags: Vec<String> = args[4].split(',').map(|s| s.trim().to_string()).collect();

    let version = catalog::version_by_year(year).expect("known LTSC year");

    // Every catalog product of this year, every component, localized names
    // and the unsupported-language markers for Visio/Project.
    let component_lists: Vec<Vec<(String, bool, officeiso_core::LocalizedText)>> =
        catalog::products_for_year(year)
            .iter()
            .map(|product| {
                product
                    .components
                    .iter()
                    .map(|c| (c.id.to_string(), c.default_installed, c.name))
                    .collect()
            })
            .collect();
    let unsupported: Vec<String> = catalog::VISIO_PROJECT_UNSUPPORTED_LANGS
        .iter()
        .map(|s| s.to_string())
        .collect();
    let products: Vec<manifest::ProductInput> = catalog::products_for_year(year)
        .iter()
        .zip(&component_lists)
        .map(|(product, components)| manifest::ProductInput {
            id: product.id,
            gvlk: Some(product.gvlk),
            default_selected: product.default_selected,
            names: product.name,
            components,
            unsupported_languages: &unsupported,
        })
        .collect();

    let languages: Vec<(String, officeiso_core::LocalizedText)> = lang_tags
        .iter()
        .map(|tag| {
            let def = catalog::languages::LANGUAGES
                .iter()
                .find(|l| l.tag.eq_ignore_ascii_case(tag))
                .unwrap_or_else(|| panic!("unknown language tag {tag}"));
            (def.tag.to_string(), def.name)
        })
        .collect();

    let input = manifest::ManifestInput {
        tool: "OfficeIsoBuilder",
        tool_version: env!("CARGO_PKG_VERSION"),
        built_at: "2026-12-07T12:00:00+08:00",
        ltsc_year: year,
        channel: version.channel,
        build,
        source: ".",
        odt_version: "16.0.20527.20150",
        architectures: &archs,
        languages: &languages,
        products: &products,
    };
    let xml = manifest::generate(&input);
    let path = out_dir.join("manifest.xml");
    std::fs::write(&path, xml).expect("write manifest");
    println!("manifest written: {}", path.display());
}
