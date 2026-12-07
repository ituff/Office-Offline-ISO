//! ODT configuration XML generation: one `/download` config per
//! architecture (Microsoft requires separate 32-bit and 64-bit downloads)
//! and one `/configure` config per install run (D-08: a single call
//! installs every selected product).
//!
//! Reference: DESIGN.md sections 8.5 and 9.6; behaviour is validated by
//! development plan tasks 0.1-0.3.

use crate::manifest::Architecture;
use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};

/// Inputs for a `/download` configuration for one architecture.
pub struct DownloadInput<'a> {
    pub architecture: Architecture,
    /// Update channel, e.g. `PerpetualVL2024`.
    pub channel: &'a str,
    /// Exact build to fetch, e.g. `16.0.17932.21140`. `None` means "latest"
    /// (the degraded mode when the release API is unreachable).
    pub version: Option<&'a str>,
    /// Cache directory for this architecture; ODT writes `Office\Data` here.
    pub source_path: &'a str,
    /// Product IDs to download. They do not change the payload size (all
    /// volume products share one stream file) but they pull product-specific
    /// language resources.
    pub product_ids: &'a [String],
    /// Language tags, e.g. `zh-cn`.
    pub languages: &'a [String],
}

/// The install run's configuration, DESIGN 9.6.
pub struct InstallInput<'a> {
    pub architecture: Architecture,
    pub channel: &'a str,
    /// Build from the manifest; locks the install to the disc's content (D-11).
    pub version: &'a str,
    /// Where `setup.exe` and `Office\Data` live on the disc, e.g. `E:\`.
    /// Written explicitly (September 2026 fix) so an elevated run cannot
    /// fall back to downloading from the network.
    pub source_path: &'a str,
    /// One entry per selected product, in manifest order.
    pub products: &'a [InstallProduct],
    pub remove_msi: bool,
    pub force_app_shutdown: bool,
}

/// A selected product of an install run.
pub struct InstallProduct {
    pub id: String,
    /// `ExcludeApp` ids: the product's manifest components that the user
    /// unchecked. Empty when everything is installed.
    pub exclude_app_ids: Vec<String>,
    /// Language tags for this product, primary first. The generator drops
    /// languages the product does not support (`unsupported_languages`).
    pub languages: Vec<String>,
    /// Language tags this product cannot take (Visio/Project limitation).
    pub unsupported_languages: Vec<String>,
}

/// Serializes a `/download` configuration for one architecture.
pub fn download_config_xml(input: &DownloadInput<'_>) -> String {
    let mut out = Vec::new();
    let mut w = Writer::new_with_indent(&mut out, b' ', 2);
    w.write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))
        .expect("write to Vec");

    w.write_event(Event::Start(BytesStart::new("Configuration")))
        .expect("write to Vec");

    let mut add = BytesStart::new("Add");
    add.push_attribute(("OfficeClientEdition", client_edition(input.architecture)));
    add.push_attribute(("Channel", input.channel));
    if let Some(version) = input.version {
        add.push_attribute(("Version", version));
    }
    add.push_attribute(("SourcePath", input.source_path));
    w.write_event(Event::Start(add)).expect("write to Vec");

    for product_id in input.product_ids {
        let mut product = BytesStart::new("Product");
        product.push_attribute(("ID", product_id.as_str()));
        w.write_event(Event::Start(product)).expect("write to Vec");
        for language in input.languages {
            let mut el = BytesStart::new("Language");
            el.push_attribute(("ID", language.as_str()));
            w.write_event(Event::Empty(el)).expect("write to Vec");
        }
        w.write_event(Event::End(BytesEnd::new("Product")))
            .expect("write to Vec");
    }

    w.write_event(Event::End(BytesEnd::new("Add")))
        .expect("write to Vec");
    w.write_event(Event::Empty(with_display_level("None")))
        .expect("write to Vec");
    w.write_event(Event::End(BytesEnd::new("Configuration")))
        .expect("write to Vec");
    String::from_utf8(out).expect("XML writer output is UTF-8")
}

/// Serializes the `/configure` configuration for one install run.
pub fn install_config_xml(input: &InstallInput<'_>) -> String {
    let mut out = Vec::new();
    let mut w = Writer::new_with_indent(&mut out, b' ', 2);
    w.write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))
        .expect("write to Vec");

    w.write_event(Event::Start(BytesStart::new("Configuration")))
        .expect("write to Vec");

    let mut add = BytesStart::new("Add");
    add.push_attribute(("OfficeClientEdition", client_edition(input.architecture)));
    add.push_attribute(("Channel", input.channel));
    add.push_attribute(("Version", input.version));
    add.push_attribute(("SourcePath", input.source_path));
    w.write_event(Event::Start(add)).expect("write to Vec");

    for product in input.products {
        let mut product_el = BytesStart::new("Product");
        product_el.push_attribute(("ID", product.id.as_str()));
        w.write_event(Event::Start(product_el))
            .expect("write to Vec");

        // Primary language first (it becomes the Office shell UI language,
        // DESIGN 9.6); unsupported languages are dropped for Visio/Project.
        let usable = |tag: &str| {
            !product
                .unsupported_languages
                .iter()
                .any(|t| t.eq_ignore_ascii_case(tag))
        };
        for language in product.languages.iter().filter(|t| usable(t)) {
            let mut el = BytesStart::new("Language");
            el.push_attribute(("ID", language.as_str()));
            w.write_event(Event::Empty(el)).expect("write to Vec");
        }
        for exclude in &product.exclude_app_ids {
            let mut el = BytesStart::new("ExcludeApp");
            el.push_attribute(("ID", exclude.as_str()));
            w.write_event(Event::Empty(el)).expect("write to Vec");
        }
        w.write_event(Event::End(BytesEnd::new("Product")))
            .expect("write to Vec");
    }

    w.write_event(Event::End(BytesEnd::new("Add")))
        .expect("write to Vec");

    if input.remove_msi {
        w.write_event(Event::Empty(BytesStart::new("RemoveMSI")))
            .expect("write to Vec");
    }
    w.write_event(Event::Empty(display_accept_eula()))
        .expect("write to Vec");
    if input.force_app_shutdown {
        let mut prop = BytesStart::new("Property");
        prop.push_attribute(("Name", "FORCEAPPSHUTDOWN"));
        prop.push_attribute(("Value", "TRUE"));
        w.write_event(Event::Empty(prop)).expect("write to Vec");
    }

    w.write_event(Event::End(BytesEnd::new("Configuration")))
        .expect("write to Vec");
    String::from_utf8(out).expect("XML writer output is UTF-8")
}

/// ODT wants `64` or `32`, not `x64`/`x86`.
const fn client_edition(architecture: Architecture) -> &'static str {
    match architecture {
        Architecture::X64 => "64",
        Architecture::X86 => "32",
    }
}

/// `<Display Level="..." />` without AcceptEULA (download config).
fn with_display_level(level: &'static str) -> BytesStart<'static> {
    let mut el = BytesStart::new("Display");
    el.push_attribute(("Level", level));
    el
}

/// `<Display Level="Full" AcceptEULA="TRUE" />`: the ODT EULA dialog must
/// never block an install started from the installer UI.
fn display_accept_eula() -> BytesStart<'static> {
    let mut el = BytesStart::new("Display");
    el.push_attribute(("Level", "Full"));
    el.push_attribute(("AcceptEULA", "TRUE"));
    el
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download_input<'a>(
        arch: Architecture,
        version: Option<&'a str>,
        products: &'a [String],
        languages: &'a [String],
    ) -> DownloadInput<'a> {
        DownloadInput {
            architecture: arch,
            channel: "PerpetualVL2024",
            version,
            source_path: r"C:\cache\PerpetualVL2024\16.0.17932.21140\x64",
            product_ids: products,
            languages,
        }
    }

    fn install_input(
        products: &[InstallProduct],
        remove_msi: bool,
        force: bool,
    ) -> InstallInput<'_> {
        InstallInput {
            architecture: Architecture::X64,
            channel: "PerpetualVL2024",
            version: "16.0.17932.21140",
            source_path: "E:\\",
            products,
            remove_msi,
            force_app_shutdown: force,
        }
    }

    #[test]
    fn download_config_lists_products_and_languages() {
        let products = vec![
            "ProPlus2024Volume".to_string(),
            "VisioPro2024Volume".to_string(),
        ];
        let languages = vec!["zh-cn".to_string(), "en-us".to_string()];
        let xml = download_config_xml(&download_input(
            Architecture::X64,
            Some("16.0.17932.21140"),
            &products,
            &languages,
        ));
        assert!(xml.contains("OfficeClientEdition=\"64\""));
        assert!(xml.contains("Channel=\"PerpetualVL2024\""));
        assert!(xml.contains("Version=\"16.0.17932.21140\""));
        assert!(xml.contains("<Product ID=\"ProPlus2024Volume\">"));
        assert!(xml.contains("<Product ID=\"VisioPro2024Volume\">"));
        assert_eq!(
            xml.matches("<Language ID=\"zh-cn\"/>").count(),
            2,
            "both products list zh-cn"
        );
        assert!(xml.contains("<Display Level=\"None\"/>"));
        assert!(!xml.contains("AcceptEULA"), "download config has no EULA");
    }

    #[test]
    fn download_config_without_version_is_valid_in_degraded_mode() {
        let products = vec!["ProPlus2024Volume".to_string()];
        let languages = vec!["ja-jp".to_string()];
        let xml = download_config_xml(&download_input(
            Architecture::X86,
            None,
            &products,
            &languages,
        ));
        assert!(
            xml.contains("OfficeClientEdition=\"32\""),
            "x86 maps to edition 32"
        );
        assert!(
            !xml.contains("Version="),
            "no Version attribute when latest"
        );
    }

    #[test]
    fn install_config_one_call_all_products_with_excludes() {
        let products = vec![
            InstallProduct {
                id: "ProPlus2024Volume".to_string(),
                exclude_app_ids: vec!["Access".to_string()],
                languages: vec!["zh-cn".to_string(), "en-us".to_string()],
                unsupported_languages: vec![],
            },
            InstallProduct {
                id: "VisioPro2024Volume".to_string(),
                exclude_app_ids: vec![],
                languages: vec!["en-us".to_string(), "zh-cn".to_string()],
                unsupported_languages: vec![],
            },
        ];
        let xml = install_input(&products, false, false);
        let xml = install_config_xml(&xml);
        assert!(
            xml.contains("SourcePath=\"E:\\\""),
            "explicit SourcePath present"
        );
        assert!(xml.contains("Version=\"16.0.17932.21140\""));
        assert!(xml.contains("<Product ID=\"ProPlus2024Volume\">"));
        assert!(xml.contains("<ExcludeApp ID=\"Access\"/>"));
        assert!(xml.contains("<Display Level=\"Full\" AcceptEULA=\"TRUE\"/>"));
        assert_eq!(
            xml.matches("<Display").count(),
            1,
            "install config must carry exactly one Display element"
        );
        assert!(!xml.contains("RemoveMSI"));
        assert!(!xml.contains("FORCEAPPSHUTDOWN"));
        // Primary language first inside the ProPlus product block.
        let proplus = xml
            .split("<Product ID=\"ProPlus2024Volume\">")
            .nth(1)
            .unwrap()
            .split("</Product>")
            .next()
            .unwrap();
        let zh = proplus
            .find("<Language ID=\"zh-cn\"/>")
            .expect("zh-cn present");
        let en = proplus
            .find("<Language ID=\"en-us\"/>")
            .expect("en-us present");
        assert!(zh < en, "primary language must be listed first");
    }

    #[test]
    fn visio_project_drop_unsupported_languages() {
        let products = vec![InstallProduct {
            id: "ProjectPro2024Volume".to_string(),
            exclude_app_ids: vec![],
            // en-gb is primary but unsupported by Project; zh-cn must take over.
            languages: vec!["en-gb".to_string(), "zh-cn".to_string()],
            unsupported_languages: vec![
                "en-gb".to_string(),
                "fr-ca".to_string(),
                "es-mx".to_string(),
            ],
        }];
        let xml = install_config_xml(&install_input(&products, true, true));
        assert!(
            !xml.contains("<Language ID=\"en-gb\"/>"),
            "unsupported language must not appear in the product block"
        );
        assert!(xml.contains("<Language ID=\"zh-cn\"/>"));
        assert!(xml.contains("<RemoveMSI/>"));
        assert!(xml.contains("<Property Name=\"FORCEAPPSHUTDOWN\" Value=\"TRUE\"/>"));
    }

    #[test]
    fn all_unsupported_languages_leaves_empty_language_list() {
        // Validation (V4) prevents reaching this state in the UI; the
        // generator itself stays deterministic.
        let products = vec![InstallProduct {
            id: "VisioPro2024Volume".to_string(),
            exclude_app_ids: vec![],
            languages: vec!["es-mx".to_string()],
            unsupported_languages: vec!["es-mx".to_string()],
        }];
        let xml = install_config_xml(&install_input(&products, false, false));
        let visio = xml
            .split("<Product ID=\"VisioPro2024Volume\">")
            .nth(1)
            .unwrap()
            .split("</Product>")
            .next()
            .unwrap();
        assert!(
            !visio.contains("<Language"),
            "no language survives the filter"
        );
    }
}
