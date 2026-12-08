//! Translations for the UI languages beyond zh/en/ja (DESIGN 9.10).
//!
//! The two programs carry their Chinese, English and Japanese text inline
//! (`loc(language, zh, en, ja)`), because those three are short and stable
//! enough to read in place. The other eight languages live here, keyed by
//! the **English source string** rather than by an id: the English text is
//! already the canonical wording, so the table is a second set of columns
//! and `loc` never has to change when a language is added.
//!
//! Consequences worth knowing:
//!
//! * A missing row, or an empty cell, falls back to English. A partially
//!   translated build still works; nothing renders blank.
//! * Rows are sorted by `en` and looked up by binary search, so adding a
//!   language is a new column, adding a string is a new row.
//! * A key that matches no call site is harmless but dead: the lookup simply
//!   never happens. `known_strings_translate` pins a sample of real keys so a
//!   wholesale break (wrong module, wrong order) cannot pass unnoticed.

mod pipeline;
mod ui;

use crate::UiLanguage;

/// Column order of [`Row::text`].
pub const COLUMNS: [UiLanguage; 8] = [
    UiLanguage::ZhTw,
    UiLanguage::Ko,
    UiLanguage::De,
    UiLanguage::Fr,
    UiLanguage::Es,
    UiLanguage::Pt,
    UiLanguage::Ru,
    UiLanguage::It,
];

/// One English source string with its translations, in [`COLUMNS`] order.
struct Row {
    en: &'static str,
    text: [&'static str; 8],
}

const fn row(en: &'static str, text: [&'static str; 8]) -> Row {
    Row { en, text }
}

/// Looks up `en` for `lang`. `None` means "render the English text".
pub fn translate(lang: UiLanguage, en: &str) -> Option<&'static str> {
    let column = COLUMNS.iter().position(|candidate| *candidate == lang)?;
    for table in [ui::ROWS, pipeline::ROWS] {
        if let Ok(index) = table.binary_search_by(|row| row.en.cmp(en)) {
            let text = table[index].text[column];
            return (!text.is_empty()).then_some(text);
        }
    }
    None
}

/// The single localization primitive shared by both programs.
///
/// zh/en/ja come from the caller; every other language comes from the table
/// above, falling back to English.
pub fn text(lang: UiLanguage, zh: &str, en: &str, ja: &str) -> String {
    match lang {
        UiLanguage::Zh => zh.to_string(),
        UiLanguage::En => en.to_string(),
        UiLanguage::Ja => ja.to_string(),
        other => translate(other, en).unwrap_or(en).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_sorted(table: &[Row], name: &str) {
        for pair in table.windows(2) {
            assert!(
                pair[0].en < pair[1].en,
                "{name}: rows out of order or duplicated: {:?} then {:?}",
                pair[0].en,
                pair[1].en
            );
        }
    }

    #[test]
    fn tables_are_sorted_and_unique() {
        check_sorted(ui::ROWS, "ui");
        check_sorted(pipeline::ROWS, "pipeline");
    }

    #[test]
    fn every_column_is_reachable() {
        assert_eq!(COLUMNS.len(), 8);
        for lang in COLUMNS {
            assert!(UiLanguage::ALL.contains(&lang));
            assert_ne!(lang, UiLanguage::En);
        }
        let unique: std::collections::HashSet<_> = COLUMNS.iter().collect();
        assert_eq!(unique.len(), COLUMNS.len());
    }

    #[test]
    fn translations_cover_the_ui_table() {
        // A row that exists in every column proves the plumbing; the count
        // guards against a table that silently loses rows on edit.
        assert!(ui::ROWS.len() > 100, "ui rows: {}", ui::ROWS.len());
        let filled = ui::ROWS
            .iter()
            .filter(|row| row.text.iter().all(|cell| !cell.is_empty()))
            .count();
        assert!(
            filled * 10 >= ui::ROWS.len() * 9,
            "only {filled}/{} rows are fully translated",
            ui::ROWS.len()
        );
    }

    #[test]
    fn known_strings_translate() {
        assert_eq!(translate(UiLanguage::De, "Next"), Some("Weiter"));
        assert_eq!(translate(UiLanguage::ZhTw, "Back"), Some("上一步"));
        assert_eq!(translate(UiLanguage::Ru, "Close"), Some("Закрыть"));
        assert_eq!(translate(UiLanguage::Fr, "not a real string"), None);
        // zh/en/ja never consult the table.
        assert_eq!(text(UiLanguage::Ja, "戻る", "Back", "戻る"), "戻る");
        assert_eq!(text(UiLanguage::Ko, "关于", "About", "情報"), "정보");
        // Unknown keys fall back to English rather than rendering blank.
        assert_eq!(text(UiLanguage::De, "关于", "About!", "情報"), "About!");
    }

    #[test]
    fn traditional_chinese_comes_from_the_table() {
        // Labels that the wizard passes as a (zh, en, ja) triple must resolve
        // to the Traditional column, not to the Simplified source text.
        let pairs = [
            ("系统", "System", "系統"),
            ("正在运行", "Running", "正在執行"),
            ("系统盘剩余", "Free on system drive", "系統碟剩餘"),
            ("光盘内容", "Disc contents", "光碟內容"),
            ("已装 Office", "Installed Office", "已裝 Office"),
            ("环境检测", "Environment check", "環境檢測"),
        ];
        for (zh, en, zh_tw) in pairs {
            assert_eq!(text(UiLanguage::ZhTw, zh, en, ""), zh_tw, "{en}");
        }
    }
}
