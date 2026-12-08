//! Keyed string table for user-visible text (DESIGN 9.10).
//!
//! Apps register their strings once (`Strings::add`) and receive a
//! [`StrKey`]; controls holding a `Localized` text re-resolve when the
//! language switches. Chinese, English and Japanese are stored inline; the
//! other UI languages resolve through `officeiso_core::i18n` and fall back to
//! English. Phase 1's start-up failure strings stay as constants for the
//! non-window error path.

use officeiso_core::UiLanguage;

/// Handle to one registered string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrKey(pub(crate) u32);

/// Per-window string table.
pub struct Strings {
    items: Vec<[String; 3]>,
    language: UiLanguage,
}

impl Strings {
    pub fn new(language: UiLanguage) -> Self {
        Self {
            items: Vec::new(),
            language,
        }
    }

    /// Registers a string in the three UI languages.
    pub fn add(&mut self, zh: &str, en: &str, ja: &str) -> StrKey {
        let key = StrKey(self.items.len() as u32);
        self.items
            .push([zh.to_string(), en.to_string(), ja.to_string()]);
        key
    }

    pub fn set_language(&mut self, language: UiLanguage) {
        self.language = language;
    }

    pub fn language(&self) -> UiLanguage {
        self.language
    }

    pub fn get(&self, key: StrKey) -> &str {
        let item = &self.items[key.0 as usize];
        let pick = |lang: UiLanguage| -> &str {
            match lang {
                UiLanguage::Zh | UiLanguage::ZhTw => &item[0],
                UiLanguage::En => &item[1],
                UiLanguage::Ja => &item[2],
                // Extra languages are keyed by their English text in the
                // shared table (DESIGN 9.10); an unknown string stays English.
                other => officeiso_core::i18n::translate(other, &item[1]).unwrap_or(&item[1]),
            }
        };
        let text = pick(self.language);
        if text.is_empty() {
            // Fall back to English, then to anything non-empty.
            let fallback = pick(UiLanguage::En);
            if !fallback.is_empty() {
                return fallback;
            }
            for lang in UiLanguage::ALL {
                let text = pick(lang);
                if !text.is_empty() {
                    return text;
                }
            }
        }
        text
    }
}

/// A keyed, localized message (constants for non-window paths).
#[derive(Clone, Copy)]
pub struct Message {
    pub zh: &'static str,
    pub en: &'static str,
    pub ja: &'static str,
}

impl Message {
    /// Always non-empty: unknown languages fall back to English.
    pub fn get(self, lang: UiLanguage) -> &'static str {
        match lang {
            UiLanguage::Zh => self.zh,
            UiLanguage::En => self.en,
            UiLanguage::Ja => self.ja,
            other => officeiso_core::i18n::translate(other, self.en).unwrap_or(self.en),
        }
    }
}

/// Picks the UI language from a system language tag (`zh-CN`, `pt-BR`, …).
pub fn ui_language_from_system_tag(tag: &str) -> UiLanguage {
    UiLanguage::from_code(tag).unwrap_or(UiLanguage::En)
}

pub const MANIFEST_MISSING: Message = Message {
    zh: "未找到 manifest.xml。请从光盘根目录启动本程序。",
    en: "manifest.xml was not found. Start this program from the disc root directory.",
    ja: "manifest.xml が見つかりません。ディスクのルートから起動してください。",
};

pub const MANIFEST_DAMAGED: Message = Message {
    zh: "manifest.xml 已损坏：见日志了解详情。",
    en: "manifest.xml is damaged; see the log for details.",
    ja: "manifest.xml が破損しています。詳細はログを参照してください。",
};

pub const MANIFEST_TOO_NEW: Message = Message {
    zh: "安装界面程序过旧，请用新版制作端重新制作光盘。",
    en: "This installer is too old for this disc; rebuild the ISO with a newer builder.",
    ja: "このインストーラーは古いため、新しい作成ツールでディスクを再作成してください。",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_tag_maps_to_ui_language() {
        assert_eq!(ui_language_from_system_tag("zh-CN"), UiLanguage::Zh);
        assert_eq!(ui_language_from_system_tag("zh-TW"), UiLanguage::ZhTw);
        assert_eq!(ui_language_from_system_tag("ja-JP"), UiLanguage::Ja);
        assert_eq!(ui_language_from_system_tag("en-US"), UiLanguage::En);
        assert_eq!(ui_language_from_system_tag("de-DE"), UiLanguage::De);
        assert_eq!(ui_language_from_system_tag("pt-BR"), UiLanguage::Pt);
        assert_eq!(ui_language_from_system_tag("xx-YY"), UiLanguage::En);
    }

    #[test]
    fn registry_falls_back_to_english() {
        let mut strings = Strings::new(UiLanguage::Ja);
        let localized = strings.add("中文", "", "日本語");
        strings.set_language(UiLanguage::Zh);
        assert_eq!(strings.get(localized), "中文");
        // ja is non-empty, so it is used directly.
        strings.set_language(UiLanguage::Ja);
        assert_eq!(strings.get(localized), "日本語");
        let with_english = strings.add("", "English", "");
        strings.set_language(UiLanguage::Ja);
        assert_eq!(strings.get(with_english), "English");
    }

    #[test]
    fn startup_messages_exist_in_three_languages() {
        for message in [MANIFEST_MISSING, MANIFEST_DAMAGED, MANIFEST_TOO_NEW] {
            for lang in UiLanguage::ALL {
                assert!(!message.get(lang).is_empty());
            }
        }
    }
}
