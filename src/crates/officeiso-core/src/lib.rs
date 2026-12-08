//! Pure logic for the Office LTSC offline ISO tools.
//!
//! This crate must stay free of `unsafe` and of any direct Win32 access:
//! it holds the catalog data, the ISO manifest, the ODT configuration
//! generation and the selection validation rules, plus a feature-gated
//! HTTP client for the Office release-history API.

pub mod catalog;
pub mod i18n;
pub mod manifest;
pub mod odt_config;
pub mod validate;

#[cfg(feature = "release-api")]
pub mod release;

/// The UI languages the tools support, matching the string tables.
///
/// The first three (zh/en/ja) are *document* languages as well: the manifest
/// carries product and language names in those three, and the ISO format is
/// defined that way. The remaining eight are UI-only and resolve through
/// [`i18n`], keyed by the English source string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiLanguage {
    Zh,
    ZhTw,
    En,
    Ja,
    Ko,
    De,
    Fr,
    Es,
    Pt,
    Ru,
    It,
}

impl UiLanguage {
    /// All UI languages, in canonical order.
    pub const ALL: [UiLanguage; 11] = [
        UiLanguage::Zh,
        UiLanguage::ZhTw,
        UiLanguage::En,
        UiLanguage::Ja,
        UiLanguage::Ko,
        UiLanguage::De,
        UiLanguage::Fr,
        UiLanguage::Es,
        UiLanguage::Pt,
        UiLanguage::Ru,
        UiLanguage::It,
    ];

    /// Languages the ISO manifest carries display names for (DESIGN 6.2).
    ///
    /// Adding a UI language must not change the manifest format: Office's own
    /// product names only exist in these three, and older builds of the
    /// installer parse exactly this set.
    pub const MANIFEST: [UiLanguage; 3] = [UiLanguage::Zh, UiLanguage::En, UiLanguage::Ja];

    /// Short code used in the manifest `Name lang="..."` attribute and in
    /// `OFFICEISO_UI_LANG`.
    pub const fn code(self) -> &'static str {
        match self {
            UiLanguage::Zh => "zh",
            UiLanguage::ZhTw => "zh-tw",
            UiLanguage::En => "en",
            UiLanguage::Ja => "ja",
            UiLanguage::Ko => "ko",
            UiLanguage::De => "de",
            UiLanguage::Fr => "fr",
            UiLanguage::Es => "es",
            UiLanguage::Pt => "pt",
            UiLanguage::Ru => "ru",
            UiLanguage::It => "it",
        }
    }

    /// The language's own name, for language pickers and logs.
    pub const fn native_name(self) -> &'static str {
        match self {
            UiLanguage::Zh => "简体中文",
            UiLanguage::ZhTw => "繁體中文",
            UiLanguage::En => "English",
            UiLanguage::Ja => "日本語",
            UiLanguage::Ko => "한국어",
            UiLanguage::De => "Deutsch",
            UiLanguage::Fr => "Français",
            UiLanguage::Es => "Español",
            UiLanguage::Pt => "Português",
            UiLanguage::Ru => "Русский",
            UiLanguage::It => "Italiano",
        }
    }

    /// Parses a code, tolerating the forms users and Windows produce:
    /// `zh-TW`, `zh_TW`, `zhtw`, `zh-Hant`, `pt-BR`, `en-US`.
    pub fn from_code(code: &str) -> Option<UiLanguage> {
        let normalized = code.trim().to_ascii_lowercase().replace('_', "-");
        let (primary, rest) = match normalized.split_once('-') {
            Some((primary, rest)) => (primary, rest),
            None => (normalized.as_str(), ""),
        };
        match (primary, rest) {
            // Chinese script/region decides Simplified vs Traditional.
            ("zh", "tw" | "hk" | "mo" | "hant") => Some(UiLanguage::ZhTw),
            ("zh", _) => Some(UiLanguage::Zh),
            ("zhtw", _) => Some(UiLanguage::ZhTw),
            ("en", _) => Some(UiLanguage::En),
            ("ja", _) => Some(UiLanguage::Ja),
            ("ko", _) => Some(UiLanguage::Ko),
            ("de", _) => Some(UiLanguage::De),
            ("fr", _) => Some(UiLanguage::Fr),
            ("es", _) => Some(UiLanguage::Es),
            ("pt", _) => Some(UiLanguage::Pt),
            ("ru", _) => Some(UiLanguage::Ru),
            ("it", _) => Some(UiLanguage::It),
            _ => None,
        }
    }
}

/// A user-visible string in the three supported UI languages.
#[derive(Clone, Copy, Debug)]
pub struct LocalizedText {
    pub zh: &'static str,
    pub en: &'static str,
    pub ja: &'static str,
}

impl LocalizedText {
    pub const fn new(zh: &'static str, en: &'static str, ja: &'static str) -> Self {
        Self { zh, en, ja }
    }

    pub const fn same(text: &'static str) -> Self {
        Self {
            zh: text,
            en: text,
            ja: text,
        }
    }

    pub fn get(self, lang: UiLanguage) -> &'static str {
        match lang {
            UiLanguage::Zh => self.zh,
            // Document data only exists in three languages; Traditional
            // Chinese readers get the Simplified text, everything else
            // gets English. UI chrome resolves through `i18n` instead.
            UiLanguage::ZhTw => self.zh,
            UiLanguage::Ja => self.ja,
            _ => self.en,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_language_codes_round_trip() {
        for lang in UiLanguage::ALL {
            assert_eq!(UiLanguage::from_code(lang.code()), Some(lang));
            assert!(!lang.native_name().is_empty());
        }
        assert_eq!(UiLanguage::from_code("de"), Some(UiLanguage::De));
        assert_eq!(UiLanguage::from_code("xx"), None);
    }

    #[test]
    fn ui_language_accepts_windows_and_bcp47_forms() {
        for code in ["zh-TW", "zh_TW", "zhtw", "zh-Hant", "zh-HK"] {
            assert_eq!(
                UiLanguage::from_code(code),
                Some(UiLanguage::ZhTw),
                "{code}"
            );
        }
        assert_eq!(UiLanguage::from_code("zh-CN"), Some(UiLanguage::Zh));
        assert_eq!(UiLanguage::from_code("zh-Hans"), Some(UiLanguage::Zh));
        assert_eq!(UiLanguage::from_code("pt-BR"), Some(UiLanguage::Pt));
        assert_eq!(UiLanguage::from_code("en-US"), Some(UiLanguage::En));
        assert_eq!(UiLanguage::from_code(" RU "), Some(UiLanguage::Ru));
    }

    #[test]
    fn manifest_languages_stay_at_three() {
        assert_eq!(UiLanguage::MANIFEST.len(), 3);
        for lang in UiLanguage::MANIFEST {
            assert!(UiLanguage::ALL.contains(&lang));
        }
    }

    #[test]
    fn localized_text_falls_back_per_language() {
        let text = LocalizedText::new("中文", "English", "日本語");
        assert_eq!(text.get(UiLanguage::Zh), "中文");
        assert_eq!(text.get(UiLanguage::En), "English");
        assert_eq!(text.get(UiLanguage::Ja), "日本語");
        assert_eq!(text.get(UiLanguage::ZhTw), "中文");
        assert_eq!(text.get(UiLanguage::De), "English");
        assert_eq!(LocalizedText::same("Word").get(UiLanguage::Ja), "Word");
    }
}
