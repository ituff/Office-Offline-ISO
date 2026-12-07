//! Pure logic for the Office LTSC offline ISO tools.
//!
//! This crate must stay free of `unsafe` and of any direct Win32 access:
//! it holds the catalog data, the ISO manifest, the ODT configuration
//! generation and the selection validation rules, plus a feature-gated
//! HTTP client for the Office release-history API.

pub mod catalog;
pub mod manifest;
pub mod odt_config;
pub mod validate;

#[cfg(feature = "release-api")]
pub mod release;

/// The UI languages the tools support, matching the string tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiLanguage {
    Zh,
    En,
    Ja,
}

impl UiLanguage {
    /// All languages, in canonical order.
    pub const ALL: [UiLanguage; 3] = [UiLanguage::Zh, UiLanguage::En, UiLanguage::Ja];

    /// Short code used in the manifest `Name lang="..."` attribute.
    pub const fn code(self) -> &'static str {
        match self {
            UiLanguage::Zh => "zh",
            UiLanguage::En => "en",
            UiLanguage::Ja => "ja",
        }
    }

    pub fn from_code(code: &str) -> Option<UiLanguage> {
        match code {
            "zh" => Some(UiLanguage::Zh),
            "en" => Some(UiLanguage::En),
            "ja" => Some(UiLanguage::Ja),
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
            UiLanguage::En => self.en,
            UiLanguage::Ja => self.ja,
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
        }
        assert_eq!(UiLanguage::from_code("de"), None);
    }

    #[test]
    fn localized_text_falls_back_per_language() {
        let text = LocalizedText::new("中文", "English", "日本語");
        assert_eq!(text.get(UiLanguage::Zh), "中文");
        assert_eq!(text.get(UiLanguage::En), "English");
        assert_eq!(text.get(UiLanguage::Ja), "日本語");
        assert_eq!(LocalizedText::same("Word").get(UiLanguage::Ja), "Word");
    }
}
