//! Product catalog: LTSC versions, volume-licensed products, components,
//! languages and GVLK keys.
//!
//! Data provenance, extracted verbatim from official Microsoft pages on
//! 2026-12-04:
//! - Product IDs 2024/2021: "Product IDs supported by the Office Deployment
//!   Tool" table on learn.microsoft.com.
//! - Product IDs 2019: "Deploy Office 2019" (learn.microsoft.com/en-us/office/2019/deploy).
//! - GVLK keys: learn.microsoft.com/en-us/office/volume-license-activation/gvlks.
//! - Components 2024 ProPlus / 2021 ProPlus: LTSC overview pages.
//! - Languages: learn.microsoft.com/en-us/microsoft-365-apps/deploy/overview-deploying-languages-microsoft-365-apps.
//!
//! Items still pending on-VM verification (development plan tasks 0.9/0.10)
//! are marked in comments: the Standard-edition component lists, the 2019/2021
//! component lists, and the exact `ExcludeApp` behaviour for Skype for
//! Business in 2024.
//!
//! Localized (zh/ja) and native language display names are project-maintained
//! display strings, not Microsoft data.

pub mod languages;

use crate::LocalizedText;

/// Office LTSC release year and its ODT update channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LtsVersion {
    /// Release year, e.g. `2024`. Also the product-ID suffix.
    pub year: u16,
    /// ODT `Channel` value, e.g. `PerpetualVL2024`.
    pub channel: &'static str,
    /// Support status shown next to the version in the UI.
    pub status: SupportStatus,
}

/// Where the version stands in Microsoft's support lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportStatus {
    /// In support.
    Supported,
    /// Mainstream support only; no extended support (LTSC 2021).
    MainstreamOnly,
    /// Out of support (Office 2019: 2025-10-14).
    EndOfSupport,
}

/// Support footnote shown under the version list, localized.
pub const SUPPORT_NOTES: LocalizedText = LocalizedText::new(
    "2019 版已于 2025 年 10 月 14 日停止支持;2021 版仅有五年主流支持,没有扩展支持。",
    "2019 reached end of support on October 14, 2025; 2021 has five years of mainstream support and no extended support.",
    "2019 は 2025 年 10 月 14 日にサポートが終了。2021 は 5 年間のメインストリーム サポートのみで、延長サポートはありません。",
);

/// The LTSC versions the tools can build, in display order.
pub const VERSIONS: [LtsVersion; 3] = [
    LtsVersion {
        year: 2024,
        channel: "PerpetualVL2024",
        status: SupportStatus::Supported,
    },
    LtsVersion {
        year: 2021,
        channel: "PerpetualVL2021",
        status: SupportStatus::MainstreamOnly,
    },
    LtsVersion {
        year: 2019,
        channel: "PerpetualVL2019",
        status: SupportStatus::EndOfSupport,
    },
];

/// Product family; decides language filtering and UI grouping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductKind {
    Office,
    Visio,
    Project,
}

/// An `ExcludeApp`-style component of an Office suite.
#[derive(Clone, Copy, Debug)]
pub struct ComponentDef {
    /// ODT `ExcludeApp` identifier, e.g. `Word` or `Lync`.
    pub id: &'static str,
    pub name: LocalizedText,
    /// Whether the component is installed when the user changes nothing.
    pub default_installed: bool,
}

/// A volume-licensed product (suite) of one LTSC version.
#[derive(Clone, Copy, Debug)]
pub struct ProductDef {
    /// ODT product ID, e.g. `ProPlus2024Volume`.
    pub id: &'static str,
    pub kind: ProductKind,
    pub name: LocalizedText,
    /// Public GVLK for KMS/AD activation, quoted from the GVLK page.
    pub gvlk: &'static str,
    /// Components the user may include or exclude. Empty for Visio/Project.
    pub components: &'static [ComponentDef],
    /// Whether the product is preselected in the installer UI.
    pub default_selected: bool,
}

/// Languages that Project and Visio do not ship (deploying-languages
/// footnote: "isn't available in Project or Visio").
pub const VISIO_PROJECT_UNSUPPORTED_LANGS: [&str; 3] = ["en-gb", "fr-ca", "es-mx"];

/// Whether Project/Visio support a language tag (case-insensitive).
pub fn supports_visio_project(lang_tag: &str) -> bool {
    !VISIO_PROJECT_UNSUPPORTED_LANGS.contains(&lang_tag.to_ascii_lowercase().as_str())
}

/// All products of one LTSC year, in display order.
pub fn products_for_year(year: u16) -> &'static [ProductDef] {
    match year {
        2024 => &PRODUCTS_2024,
        2021 => &PRODUCTS_2021,
        2019 => &PRODUCTS_2019,
        _ => &[],
    }
}

pub fn version_by_year(year: u16) -> Option<&'static LtsVersion> {
    VERSIONS.iter().find(|v| v.year == year)
}

/// Locates a product by ODT product ID across all years.
pub fn product_by_id(product_id: &str) -> Option<&'static ProductDef> {
    products_for_year(2024)
        .iter()
        .chain(products_for_year(2021))
        .chain(products_for_year(2019))
        .find(|p| p.id == product_id)
}

/// Component shorthand: display name equals the ExcludeApp id in every UI
/// language (Word, Excel, ... are brand names).
macro_rules! component {
    (installed $id:literal) => {
        ComponentDef {
            id: $id,
            name: LocalizedText::same($id),
            default_installed: true,
        }
    };
    (optional $id:literal) => {
        ComponentDef {
            id: $id,
            name: LocalizedText::same($id),
            default_installed: false,
        }
    };
}

// ---------------------------------------------------------------------------
// 2024
// ---------------------------------------------------------------------------

/// 2024 ProPlus: verified against the LTSC 2024 overview. Skype for Business
/// (Lync) is "available as an optional install during setup"; whether it is
/// installed by simply omitting the ExcludeApp entry is task 0.5's spike.
static COMPONENTS_PROPLUS_2024: [ComponentDef; 7] = [
    component!(installed "Word"),
    component!(installed "Excel"),
    component!(installed "PowerPoint"),
    component!(installed "Outlook"),
    component!(installed "OneNote"),
    component!(installed "Access"),
    component!(optional "Lync"), // Skype for Business
];

/// 2024 Standard: the five core apps. Whether Skype for Business exists in
/// Standard 2024 is pending task 0.10.
static COMPONENTS_STANDARD_2024: [ComponentDef; 5] = [
    component!(installed "Word"),
    component!(installed "Excel"),
    component!(installed "PowerPoint"),
    component!(installed "Outlook"),
    component!(installed "OneNote"),
];

pub static PRODUCTS_2024: [ProductDef; 6] = [
    ProductDef {
        id: "ProPlus2024Volume",
        kind: ProductKind::Office,
        name: LocalizedText::new(
            "Office LTSC 专业增强版 2024",
            "Office LTSC Professional Plus 2024",
            "Office LTSC プロフェッショナル プラス 2024",
        ),
        gvlk: "XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB",
        components: &COMPONENTS_PROPLUS_2024,
        default_selected: true,
    },
    ProductDef {
        id: "Standard2024Volume",
        kind: ProductKind::Office,
        name: LocalizedText::new(
            "Office LTSC 标准版 2024",
            "Office LTSC Standard 2024",
            "Office LTSC スタンダード 2024",
        ),
        gvlk: "V28N4-JG22K-W66P8-VTMGK-H6HGR",
        components: &COMPONENTS_STANDARD_2024,
        default_selected: false,
    },
    ProductDef {
        id: "VisioPro2024Volume",
        kind: ProductKind::Visio,
        name: LocalizedText::new(
            "Visio LTSC 专业版 2024",
            "Visio LTSC Professional 2024",
            "Visio LTSC プロフェッショナル 2024",
        ),
        gvlk: "B7TN8-FJ8V3-7QYCP-HQPMV-YY89G",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "VisioStd2024Volume",
        kind: ProductKind::Visio,
        name: LocalizedText::new(
            "Visio LTSC 标准版 2024",
            "Visio LTSC Standard 2024",
            "Visio LTSC スタンダード 2024",
        ),
        gvlk: "JMMVY-XFNQC-KK4HK-9H7R3-WQQTV",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "ProjectPro2024Volume",
        kind: ProductKind::Project,
        name: LocalizedText::new(
            "Project 专业版 2024",
            "Project Professional 2024",
            "Project プロフェッショナル 2024",
        ),
        gvlk: "FQQ23-N4YCY-73HQ3-FM9WC-76HF4",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "ProjectStd2024Volume",
        kind: ProductKind::Project,
        name: LocalizedText::new(
            "Project 标准版 2024",
            "Project Standard 2024",
            "Project スタンダード 2024",
        ),
        gvlk: "PD3TT-NTHQQ-VC7CY-MFXK3-G87F8",
        components: &[],
        default_selected: false,
    },
];

// ---------------------------------------------------------------------------
// 2021
// ---------------------------------------------------------------------------

/// 2021 ProPlus: overview lists Access, Excel, OneNote, Outlook, PowerPoint,
/// Publisher, Skype for Business, Teams, Word. The Teams statement changed on
/// the page over time; Teams defaults to not installed (task 0.9 confirms).
static COMPONENTS_PROPLUS_2021: [ComponentDef; 9] = [
    component!(installed "Word"),
    component!(installed "Excel"),
    component!(installed "PowerPoint"),
    component!(installed "Outlook"),
    component!(installed "OneNote"),
    component!(installed "Access"),
    component!(installed "Publisher"),
    component!(installed "Lync"), // Skype for Business
    component!(optional "Teams"),
];

/// 2021 Standard: core apps plus Publisher and Skype for Business
/// (pending task 0.9 on-VM verification).
static COMPONENTS_STANDARD_2021: [ComponentDef; 7] = [
    component!(installed "Word"),
    component!(installed "Excel"),
    component!(installed "PowerPoint"),
    component!(installed "Outlook"),
    component!(installed "OneNote"),
    component!(installed "Publisher"),
    component!(installed "Lync"), // Skype for Business
];

pub static PRODUCTS_2021: [ProductDef; 6] = [
    ProductDef {
        id: "ProPlus2021Volume",
        kind: ProductKind::Office,
        name: LocalizedText::new(
            "Office LTSC 专业增强版 2021",
            "Office LTSC Professional Plus 2021",
            "Office LTSC プロフェッショナル プラス 2021",
        ),
        gvlk: "FXYTK-NJJ8C-GB6DW-3DYQT-6F7TH",
        components: &COMPONENTS_PROPLUS_2021,
        default_selected: true,
    },
    ProductDef {
        id: "Standard2021Volume",
        kind: ProductKind::Office,
        name: LocalizedText::new(
            "Office LTSC 标准版 2021",
            "Office LTSC Standard 2021",
            "Office LTSC スタンダード 2021",
        ),
        gvlk: "KDX7X-BNVR8-TXXGX-4Q7Y8-78VT3",
        components: &COMPONENTS_STANDARD_2021,
        default_selected: false,
    },
    ProductDef {
        id: "VisioPro2021Volume",
        kind: ProductKind::Visio,
        name: LocalizedText::new(
            "Visio LTSC 专业版 2021",
            "Visio LTSC Professional 2021",
            "Visio LTSC プロフェッショナル 2021",
        ),
        gvlk: "KNH8D-FGHT4-T8RK3-CTDYJ-K2HT4",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "VisioStd2021Volume",
        kind: ProductKind::Visio,
        name: LocalizedText::new(
            "Visio LTSC 标准版 2021",
            "Visio LTSC Standard 2021",
            "Visio LTSC スタンダード 2021",
        ),
        gvlk: "MJVNY-BYWPY-CWV6J-2RKRT-4M8QG",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "ProjectPro2021Volume",
        kind: ProductKind::Project,
        name: LocalizedText::new(
            "Project 专业版 2021",
            "Project Professional 2021",
            "Project プロフェッショナル 2021",
        ),
        gvlk: "FTNWT-C6WBT-8HMGF-K9PRX-QV9H8",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "ProjectStd2021Volume",
        kind: ProductKind::Project,
        name: LocalizedText::new(
            "Project 标准版 2021",
            "Project Standard 2021",
            "Project スタンダード 2021",
        ),
        gvlk: "J2JDC-NJCYY-9RGQ4-YXWMH-T3D4T",
        components: &[],
        default_selected: false,
    },
];

// ---------------------------------------------------------------------------
// 2019
// ---------------------------------------------------------------------------

/// 2019 ProPlus: Word, Excel, PowerPoint, Outlook, OneNote (2016 edition
/// installed alongside), Access, Publisher, Skype for Business. No Teams in
/// 2019 (pending task 0.9 on-VM verification).
static COMPONENTS_PROPLUS_2019: [ComponentDef; 8] = [
    component!(installed "Word"),
    component!(installed "Excel"),
    component!(installed "PowerPoint"),
    component!(installed "Outlook"),
    component!(installed "OneNote"),
    component!(installed "Access"),
    component!(installed "Publisher"),
    component!(installed "Lync"), // Skype for Business
];

/// 2019 Standard (pending task 0.9 on-VM verification).
static COMPONENTS_STANDARD_2019: [ComponentDef; 7] = [
    component!(installed "Word"),
    component!(installed "Excel"),
    component!(installed "PowerPoint"),
    component!(installed "Outlook"),
    component!(installed "OneNote"),
    component!(installed "Publisher"),
    component!(installed "Lync"), // Skype for Business
];

pub static PRODUCTS_2019: [ProductDef; 6] = [
    ProductDef {
        id: "ProPlus2019Volume",
        kind: ProductKind::Office,
        name: LocalizedText::new(
            "Office 专业增强版 2019",
            "Office Professional Plus 2019",
            "Office プロフェッショナル プラス 2019",
        ),
        gvlk: "NMMKJ-6RK4F-KMJVX-8D9MJ-6MWKP",
        components: &COMPONENTS_PROPLUS_2019,
        default_selected: true,
    },
    ProductDef {
        id: "Standard2019Volume",
        kind: ProductKind::Office,
        name: LocalizedText::new(
            "Office 标准版 2019",
            "Office Standard 2019",
            "Office スタンダード 2019",
        ),
        gvlk: "6NWWJ-YQWMR-QKGCB-6TMB3-9D9HK",
        components: &COMPONENTS_STANDARD_2019,
        default_selected: false,
    },
    ProductDef {
        id: "VisioPro2019Volume",
        kind: ProductKind::Visio,
        name: LocalizedText::new(
            "Visio 专业版 2019",
            "Visio Professional 2019",
            "Visio プロフェッショナル 2019",
        ),
        gvlk: "9BGNQ-K37YR-RQHF2-38RQ3-7VCBB",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "VisioStd2019Volume",
        kind: ProductKind::Visio,
        name: LocalizedText::new(
            "Visio 标准版 2019",
            "Visio Standard 2019",
            "Visio スタンダード 2019",
        ),
        gvlk: "7TQNQ-K3YQQ-3PFH7-CCPPM-X4VQ2",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "ProjectPro2019Volume",
        kind: ProductKind::Project,
        name: LocalizedText::new(
            "Project 专业版 2019",
            "Project Professional 2019",
            "Project プロフェッショナル 2019",
        ),
        gvlk: "B4NPR-3FKK7-T2MBV-FRQ4W-PKD2B",
        components: &[],
        default_selected: false,
    },
    ProductDef {
        id: "ProjectStd2019Volume",
        kind: ProductKind::Project,
        name: LocalizedText::new(
            "Project 标准版 2019",
            "Project Standard 2019",
            "Project スタンダード 2019",
        ),
        gvlk: "C4F7P-NCP8C-6CQPT-MQHV9-JXD2M",
        components: &[],
        default_selected: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_year_has_six_products_with_unique_ids() {
        for version in VERSIONS {
            let products = products_for_year(version.year);
            assert_eq!(products.len(), 6, "year {}", version.year);
            let mut ids: Vec<_> = products.iter().map(|p| p.id).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), 6);
        }
    }

    #[test]
    fn product_ids_follow_year_pattern() {
        assert_eq!(PRODUCTS_2024[0].id, "ProPlus2024Volume");
        assert_eq!(PRODUCTS_2021[2].id, "VisioPro2021Volume");
        assert_eq!(PRODUCTS_2019[4].id, "ProjectPro2019Volume");
        assert!(product_by_id("ProPlus2024Volume").is_some());
        assert!(product_by_id("NoSuch2024Volume").is_none());
    }

    #[test]
    fn gvlk_keys_match_official_shape() {
        // Five groups of five characters, dash separated.
        for year in [2024, 2021, 2019] {
            for product in products_for_year(year) {
                let groups: Vec<_> = product.gvlk.split('-').collect();
                assert_eq!(groups.len(), 5, "{}", product.id);
                for group in groups {
                    assert_eq!(group.len(), 5, "{}", product.id);
                    assert!(
                        group
                            .chars()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()),
                        "{}",
                        product.id
                    );
                }
            }
        }
    }

    #[test]
    fn default_products_are_the_office_proplus_suites() {
        for year in [2024, 2021, 2019] {
            let defaults: Vec<_> = products_for_year(year)
                .iter()
                .filter(|p| p.default_selected)
                .collect();
            assert_eq!(defaults.len(), 1, "year {year}");
            assert!(defaults[0].id.starts_with("ProPlus"));
        }
    }

    #[test]
    fn proplus_suites_have_components_and_visio_project_none() {
        for year in [2024, 2021, 2019] {
            for product in products_for_year(year) {
                match product.kind {
                    ProductKind::Office => {
                        assert!(!product.components.is_empty(), "{}", product.id);
                        assert!(
                            product
                                .components
                                .iter()
                                .all(|c| c.default_installed || c.id == "Lync" || c.id == "Teams"),
                            "{} has unexpected optional component",
                            product.id
                        );
                    }
                    _ => assert!(product.components.is_empty(), "{}", product.id),
                }
            }
        }
    }

    #[test]
    fn visio_project_language_support() {
        assert!(!supports_visio_project("en-gb"));
        assert!(!supports_visio_project("fr-ca"));
        assert!(!supports_visio_project("es-mx"));
        assert!(!supports_visio_project("en-GB")); // matching is case-insensitive
        assert!(supports_visio_project("ja-jp"));
    }

    #[test]
    fn version_lookup() {
        assert_eq!(
            version_by_year(2024).map(|v| v.channel),
            Some("PerpetualVL2024")
        );
        assert_eq!(version_by_year(2022), None);
    }
}
