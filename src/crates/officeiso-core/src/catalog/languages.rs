//! Language catalog, ~95 languages the Office Deployment Tool supports.
//!
//! Tags and English names are quoted verbatim from the Microsoft deploying
//! languages page (2026-12-04). The `project_visio` flag is `false` exactly
//! for the languages the page footnotes as unavailable in Project/Visio
//! (en-GB, fr-CA, es-MX). Native/zh/ja names are project display strings.

use crate::LocalizedText;

/// One language the ISO can contain.
#[derive(Clone, Copy, Debug)]
pub struct LanguageDef {
    /// ODT language tag, e.g. `zh-cn` (lowercase as ODT expects).
    pub tag: &'static str,
    /// English name from the Microsoft page.
    pub name: LocalizedText,
    /// Native name of the language, shown as a secondary label.
    pub native: &'static str,
    /// Whether Project and Visio support this language.
    pub project_visio: bool,
}

impl LanguageDef {
    /// Display text for list rows: `zh-cn · 中文（简体） · Chinese (Simplified)`.
    pub fn display(self, lang: crate::UiLanguage) -> String {
        format!("{} · {}", self.name.get(lang), self.native)
    }
}

/// All languages in the catalog, in the Microsoft page order (alphabetical).
pub static LANGUAGES: [LanguageDef; 95] = [
    LanguageDef {
        tag: "af-za",
        name: LocalizedText::new("南非荷兰语", "Afrikaans", "アフリカーンス語"),
        native: "Afrikaans",
        project_visio: true,
    },
    LanguageDef {
        tag: "sq-al",
        name: LocalizedText::new("阿尔巴尼亚语", "Albanian", "アルバニア語"),
        native: "Shqip",
        project_visio: true,
    },
    LanguageDef {
        tag: "ar-sa",
        name: LocalizedText::new("阿拉伯语", "Arabic", "アラビア語"),
        native: "العربية",
        project_visio: true,
    },
    LanguageDef {
        tag: "hy-am",
        name: LocalizedText::new("亚美尼亚语", "Armenian", "アルメニア語"),
        native: "Հայերեն",
        project_visio: true,
    },
    LanguageDef {
        tag: "as-in",
        name: LocalizedText::new("阿萨姆语", "Assamese", "アッサム語"),
        native: "অসমীয়া",
        project_visio: true,
    },
    LanguageDef {
        tag: "az-latn-az",
        name: LocalizedText::new(
            "阿塞拜疆语（拉丁）",
            "Azerbaijani (Latin)",
            "アゼルバイジャン語（ラテン）",
        ),
        native: "Azərbaycan",
        project_visio: true,
    },
    LanguageDef {
        tag: "bn-bd",
        name: LocalizedText::new(
            "孟加拉语（孟加拉国）",
            "Bangla (Bangladesh)",
            "ベンガル語（バングラデシュ）",
        ),
        native: "বাংলা",
        project_visio: true,
    },
    LanguageDef {
        tag: "bn-in",
        name: LocalizedText::new(
            "孟加拉语（印度）",
            "Bangla (Bengali India)",
            "ベンガル語（インド）",
        ),
        native: "বাংলা",
        project_visio: true,
    },
    LanguageDef {
        tag: "eu-es",
        name: LocalizedText::new("巴斯克语", "Basque (Basque)", "バスク語"),
        native: "Euskara",
        project_visio: true,
    },
    LanguageDef {
        tag: "bs-latn-ba",
        name: LocalizedText::new(
            "波斯尼亚语（拉丁）",
            "Bosnian (Latin)",
            "ボスニア語（ラテン）",
        ),
        native: "Bosanski",
        project_visio: true,
    },
    LanguageDef {
        tag: "bg-bg",
        name: LocalizedText::new("保加利亚语", "Bulgarian", "ブルガリア語"),
        native: "Български",
        project_visio: true,
    },
    LanguageDef {
        tag: "ca-es",
        name: LocalizedText::new("加泰罗尼亚语", "Catalan", "カタルーニャ語"),
        native: "Català",
        project_visio: true,
    },
    LanguageDef {
        tag: "ca-es-valencia",
        name: LocalizedText::new(
            "加泰罗尼亚语（瓦伦西亚）",
            "Catalan (Valencia)",
            "カタルーニャ語（バレンシア）",
        ),
        native: "Català (Valencià)",
        project_visio: true,
    },
    LanguageDef {
        tag: "zh-cn",
        name: LocalizedText::new("中文（简体）", "Chinese (Simplified)", "中国語（簡体字）"),
        native: "简体中文",
        project_visio: true,
    },
    LanguageDef {
        tag: "zh-tw",
        name: LocalizedText::new("中文（繁体）", "Chinese (Traditional)", "中国語（繁体字）"),
        native: "繁體中文",
        project_visio: true,
    },
    LanguageDef {
        tag: "hr-hr",
        name: LocalizedText::new("克罗地亚语", "Croatian", "クロアチア語"),
        native: "Hrvatski",
        project_visio: true,
    },
    LanguageDef {
        tag: "cs-cz",
        name: LocalizedText::new("捷克语", "Czech", "チェコ語"),
        native: "Čeština",
        project_visio: true,
    },
    LanguageDef {
        tag: "da-dk",
        name: LocalizedText::new("丹麦语", "Danish", "デンマーク語"),
        native: "Dansk",
        project_visio: true,
    },
    LanguageDef {
        tag: "nl-nl",
        name: LocalizedText::new("荷兰语", "Dutch", "オランダ語"),
        native: "Nederlands",
        project_visio: true,
    },
    LanguageDef {
        tag: "en-us",
        name: LocalizedText::new("英语", "English", "英語"),
        native: "English",
        project_visio: true,
    },
    LanguageDef {
        tag: "en-gb",
        name: LocalizedText::new("英语（英国）", "English UK", "英語（イギリス）"),
        native: "English (United Kingdom)",
        project_visio: false,
    },
    LanguageDef {
        tag: "et-ee",
        name: LocalizedText::new("爱沙尼亚语", "Estonian", "エストニア語"),
        native: "Eesti",
        project_visio: true,
    },
    LanguageDef {
        tag: "fi-fi",
        name: LocalizedText::new("芬兰语", "Finnish", "フィンランド語"),
        native: "Suomi",
        project_visio: true,
    },
    LanguageDef {
        tag: "fr-fr",
        name: LocalizedText::new("法语", "French", "フランス語"),
        native: "Français",
        project_visio: true,
    },
    LanguageDef {
        tag: "fr-ca",
        name: LocalizedText::new("法语（加拿大）", "French Canada", "フランス語（カナダ）"),
        native: "Français (Canada)",
        project_visio: false,
    },
    LanguageDef {
        tag: "gl-es",
        name: LocalizedText::new("加利西亚语", "Galician", "ガリシア語"),
        native: "Galego",
        project_visio: true,
    },
    LanguageDef {
        tag: "ka-ge",
        name: LocalizedText::new("格鲁吉亚语", "Georgian", "グルジア語"),
        native: "ქართული",
        project_visio: true,
    },
    LanguageDef {
        tag: "de-de",
        name: LocalizedText::new("德语", "German", "ドイツ語"),
        native: "Deutsch",
        project_visio: true,
    },
    LanguageDef {
        tag: "el-gr",
        name: LocalizedText::new("希腊语", "Greek", "ギリシャ語"),
        native: "Ελληνικά",
        project_visio: true,
    },
    LanguageDef {
        tag: "gu-in",
        name: LocalizedText::new("古吉拉特语", "Gujarati", "グジャラート語"),
        native: "ગુજરાતી",
        project_visio: true,
    },
    LanguageDef {
        tag: "ha-latn-ng",
        name: LocalizedText::new("豪萨语", "Hausa", "ハウサ語"),
        native: "Hausa",
        project_visio: true,
    },
    LanguageDef {
        tag: "he-il",
        name: LocalizedText::new("希伯来语", "Hebrew", "ヘブライ語"),
        native: "עברית",
        project_visio: true,
    },
    LanguageDef {
        tag: "hi-in",
        name: LocalizedText::new("印地语", "Hindi", "ヒンディー語"),
        native: "हिन्दी",
        project_visio: true,
    },
    LanguageDef {
        tag: "hu-hu",
        name: LocalizedText::new("匈牙利语", "Hungarian", "ハンガリー語"),
        native: "Magyar",
        project_visio: true,
    },
    LanguageDef {
        tag: "is-is",
        name: LocalizedText::new("冰岛语", "Icelandic", "アイスランド語"),
        native: "Íslenska",
        project_visio: true,
    },
    LanguageDef {
        tag: "ig-ng",
        name: LocalizedText::new("伊博语", "Igbo", "イグボ語"),
        native: "Igbo",
        project_visio: true,
    },
    LanguageDef {
        tag: "id-id",
        name: LocalizedText::new("印度尼西亚语", "Indonesian", "インドネシア語"),
        native: "Bahasa Indonesia",
        project_visio: true,
    },
    LanguageDef {
        tag: "ga-ie",
        name: LocalizedText::new("爱尔兰语", "Irish", "アイルランド語"),
        native: "Gaeilge",
        project_visio: true,
    },
    LanguageDef {
        tag: "xh-za",
        name: LocalizedText::new("科萨语", "isiXhosa", "コーサ語"),
        native: "isiXhosa",
        project_visio: true,
    },
    LanguageDef {
        tag: "zu-za",
        name: LocalizedText::new("祖鲁语", "isiZulu", "ズールー語"),
        native: "isiZulu",
        project_visio: true,
    },
    LanguageDef {
        tag: "it-it",
        name: LocalizedText::new("意大利语", "Italian", "イタリア語"),
        native: "Italiano",
        project_visio: true,
    },
    LanguageDef {
        tag: "ja-jp",
        name: LocalizedText::new("日语", "Japanese", "日本語"),
        native: "日本語",
        project_visio: true,
    },
    LanguageDef {
        tag: "kn-in",
        name: LocalizedText::new("卡纳达语", "Kannada", "カンナダ語"),
        native: "ಕನ್ನಡ",
        project_visio: true,
    },
    LanguageDef {
        tag: "kk-kz",
        name: LocalizedText::new("哈萨克语", "Kazakh", "カザフ語"),
        native: "Қазақ тілі",
        project_visio: true,
    },
    LanguageDef {
        tag: "rw-rw",
        name: LocalizedText::new("卢旺达语", "Kinyarwanda", "キニアルワンダ語"),
        native: "Kinyarwanda",
        project_visio: true,
    },
    LanguageDef {
        tag: "sw-ke",
        name: LocalizedText::new("斯瓦希里语", "KiSwahili", "スワヒリ語"),
        native: "Kiswahili",
        project_visio: true,
    },
    LanguageDef {
        tag: "kok-in",
        name: LocalizedText::new("孔卡尼语", "Konkani", "コンカニ語"),
        native: "कोंकणी",
        project_visio: true,
    },
    LanguageDef {
        tag: "ko-kr",
        name: LocalizedText::new("韩国语", "Korean", "韓国語"),
        native: "한국어",
        project_visio: true,
    },
    LanguageDef {
        tag: "ky-kg",
        name: LocalizedText::new("吉尔吉斯语", "Kyrgyz", "キルギス語"),
        native: "Кыргызча",
        project_visio: true,
    },
    LanguageDef {
        tag: "lv-lv",
        name: LocalizedText::new("拉脱维亚语", "Latvian", "ラトビア語"),
        native: "Latviešu",
        project_visio: true,
    },
    LanguageDef {
        tag: "lt-lt",
        name: LocalizedText::new("立陶宛语", "Lithuanian", "リトアニア語"),
        native: "Lietuvių",
        project_visio: true,
    },
    LanguageDef {
        tag: "lb-lu",
        name: LocalizedText::new("卢森堡语", "Luxembourgish", "ルクセンブルク語"),
        native: "Lëtzebuergesch",
        project_visio: true,
    },
    LanguageDef {
        tag: "mk-mk",
        name: LocalizedText::new("马其顿语", "Macedonian (North Macedonia)", "マケドニア語"),
        native: "Македонски",
        project_visio: true,
    },
    LanguageDef {
        tag: "ms-my",
        name: LocalizedText::new("马来语", "Malay (Latin)", "マレー語"),
        native: "Bahasa Melayu",
        project_visio: true,
    },
    LanguageDef {
        tag: "ml-in",
        name: LocalizedText::new("马拉雅拉姆语", "Malayalam", "マラヤーラム語"),
        native: "മലയാളം",
        project_visio: true,
    },
    LanguageDef {
        tag: "mt-mt",
        name: LocalizedText::new("马耳他语", "Maltese", "マルタ語"),
        native: "Malti",
        project_visio: true,
    },
    LanguageDef {
        tag: "mi-nz",
        name: LocalizedText::new("毛利语", "Maori", "マオリ語"),
        native: "Te Reo Māori",
        project_visio: true,
    },
    LanguageDef {
        tag: "mr-in",
        name: LocalizedText::new("马拉地语", "Marathi", "マラーティー語"),
        native: "मराठी",
        project_visio: true,
    },
    LanguageDef {
        tag: "ne-np",
        name: LocalizedText::new("尼泊尔语", "Nepali", "ネパール語"),
        native: "नेपाली",
        project_visio: true,
    },
    LanguageDef {
        tag: "nb-no",
        name: LocalizedText::new(
            "挪威语（书面）",
            "Norwegian Bokmål",
            "ノルウェー語（ブークモール）",
        ),
        native: "Norsk bokmål",
        project_visio: true,
    },
    LanguageDef {
        tag: "nn-no",
        name: LocalizedText::new(
            "挪威语（新）",
            "Norwegian Nynorsk",
            "ノルウェー語（ニーノシュク）",
        ),
        native: "Norsk nynorsk",
        project_visio: true,
    },
    LanguageDef {
        tag: "or-in",
        name: LocalizedText::new("奥里亚语", "Odia", "オディア語"),
        native: "ଓଡ଼ିଆ",
        project_visio: true,
    },
    LanguageDef {
        tag: "ps-af",
        name: LocalizedText::new("普什图语", "Pashto", "パシュトゥー語"),
        native: "پښتو",
        project_visio: true,
    },
    LanguageDef {
        tag: "fa-ir",
        name: LocalizedText::new("波斯语", "Persian", "ペルシア語"),
        native: "فارسی",
        project_visio: true,
    },
    LanguageDef {
        tag: "pl-pl",
        name: LocalizedText::new("波兰语", "Polish", "ポーランド語"),
        native: "Polski",
        project_visio: true,
    },
    LanguageDef {
        tag: "pt-pt",
        name: LocalizedText::new(
            "葡萄牙语（葡萄牙）",
            "Portuguese (Portugal)",
            "ポルトガル語（ポルトガル）",
        ),
        native: "Português",
        project_visio: true,
    },
    LanguageDef {
        tag: "pt-br",
        name: LocalizedText::new(
            "葡萄牙语（巴西）",
            "Portuguese (Brazil)",
            "ポルトガル語（ブラジル）",
        ),
        native: "Português (Brasil)",
        project_visio: true,
    },
    LanguageDef {
        tag: "pa-in",
        name: LocalizedText::new(
            "旁遮普语（古鲁穆奇）",
            "Punjabi (Gurmukhi)",
            "パンジャブ語（グルムキー）",
        ),
        native: "ਪੰਜਾਬੀ",
        project_visio: true,
    },
    LanguageDef {
        tag: "ro-ro",
        name: LocalizedText::new("罗马尼亚语", "Romanian", "ルーマニア語"),
        native: "Română",
        project_visio: true,
    },
    LanguageDef {
        tag: "rm-ch",
        name: LocalizedText::new("罗曼什语", "Romansh", "ロマンシュ語"),
        native: "Rumantsch",
        project_visio: true,
    },
    LanguageDef {
        tag: "ru-ru",
        name: LocalizedText::new("俄语", "Russian", "ロシア語"),
        native: "Русский",
        project_visio: true,
    },
    LanguageDef {
        tag: "gd-gb",
        name: LocalizedText::new(
            "苏格兰盖尔语",
            "Scottish Gaelic",
            "スコットランド・ゲール語",
        ),
        native: "Gàidhlig",
        project_visio: true,
    },
    LanguageDef {
        tag: "sr-cyrl-rs",
        name: LocalizedText::new(
            "塞尔维亚语（西里尔）",
            "Serbian (Cyrillic, Serbia)",
            "セルビア語（キリル）",
        ),
        native: "Српски",
        project_visio: true,
    },
    LanguageDef {
        tag: "sr-latn-rs",
        name: LocalizedText::new(
            "塞尔维亚语（拉丁）",
            "Serbian (Latin, Serbia)",
            "セルビア語（ラテン）",
        ),
        native: "Srpski",
        project_visio: true,
    },
    LanguageDef {
        tag: "sr-cyrl-ba",
        name: LocalizedText::new(
            "塞尔维亚语（西里尔，波黑）",
            "Serbian (Cyrillic, Bosnia & Herzegovina)",
            "セルビア語（キリル、ボスニア・ヘルツェゴビナ）",
        ),
        native: "Српски",
        project_visio: true,
    },
    LanguageDef {
        tag: "nso-za",
        name: LocalizedText::new("北索托语", "Sesotho sa Leboa", "北ソト語"),
        native: "Sesotho sa Leboa",
        project_visio: true,
    },
    LanguageDef {
        tag: "tn-za",
        name: LocalizedText::new("茨瓦纳语", "Setswana", "ツワナ語"),
        native: "Setswana",
        project_visio: true,
    },
    LanguageDef {
        tag: "si-lk",
        name: LocalizedText::new("僧伽罗语", "Sinhala", "シンハラ語"),
        native: "සිංහල",
        project_visio: true,
    },
    LanguageDef {
        tag: "sk-sk",
        name: LocalizedText::new("斯洛伐克语", "Slovak", "スロバキア語"),
        native: "Slovenčina",
        project_visio: true,
    },
    LanguageDef {
        tag: "sl-si",
        name: LocalizedText::new("斯洛文尼亚语", "Slovenian", "スロベニア語"),
        native: "Slovenščina",
        project_visio: true,
    },
    LanguageDef {
        tag: "es-es",
        name: LocalizedText::new("西班牙语", "Spanish", "スペイン語"),
        native: "Español",
        project_visio: true,
    },
    LanguageDef {
        tag: "es-mx",
        name: LocalizedText::new(
            "西班牙语（墨西哥）",
            "Spanish Mexico",
            "スペイン語（メキシコ）",
        ),
        native: "Español (México)",
        project_visio: false,
    },
    LanguageDef {
        tag: "sv-se",
        name: LocalizedText::new("瑞典语", "Swedish", "スウェーデン語"),
        native: "Svenska",
        project_visio: true,
    },
    LanguageDef {
        tag: "ta-in",
        name: LocalizedText::new("泰米尔语", "Tamil", "タミル語"),
        native: "தமிழ்",
        project_visio: true,
    },
    LanguageDef {
        tag: "tt-ru",
        name: LocalizedText::new("鞑靼语", "Tatar (Cyrillic)", "タタール語"),
        native: "Татарча",
        project_visio: true,
    },
    LanguageDef {
        tag: "te-in",
        name: LocalizedText::new("泰卢固语", "Telugu", "テルグ語"),
        native: "తెలుగు",
        project_visio: true,
    },
    LanguageDef {
        tag: "th-th",
        name: LocalizedText::new("泰语", "Thai", "タイ語"),
        native: "ไทย",
        project_visio: true,
    },
    LanguageDef {
        tag: "tr-tr",
        name: LocalizedText::new("土耳其语", "Turkish", "トルコ語"),
        native: "Türkçe",
        project_visio: true,
    },
    LanguageDef {
        tag: "uk-ua",
        name: LocalizedText::new("乌克兰语", "Ukrainian", "ウクライナ語"),
        native: "Українська",
        project_visio: true,
    },
    LanguageDef {
        tag: "ur-pk",
        name: LocalizedText::new("乌尔都语", "Urdu", "ウルドゥー語"),
        native: "اردو",
        project_visio: true,
    },
    LanguageDef {
        tag: "uz-latn-uz",
        name: LocalizedText::new(
            "乌兹别克语（拉丁）",
            "Uzbek (Latin)",
            "ウズベク語（ラテン）",
        ),
        native: "Oʻzbek",
        project_visio: true,
    },
    LanguageDef {
        tag: "vi-vn",
        name: LocalizedText::new("越南语", "Vietnamese", "ベトナム語"),
        native: "Tiếng Việt",
        project_visio: true,
    },
    LanguageDef {
        tag: "cy-gb",
        name: LocalizedText::new("威尔士语", "Welsh", "ウェールズ語"),
        native: "Cymraeg",
        project_visio: true,
    },
    LanguageDef {
        tag: "wo-sn",
        name: LocalizedText::new("沃洛夫语", "Wolof", "ウォロフ語"),
        native: "Wolof",
        project_visio: true,
    },
    LanguageDef {
        tag: "yo-ng",
        name: LocalizedText::new("约鲁巴语", "Yoruba", "ヨルバ語"),
        native: "Yorùbá",
        project_visio: true,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn tags_are_unique_and_lowercase() {
        let mut seen = HashSet::new();
        for lang in LANGUAGES {
            assert!(
                lang.tag.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{}",
                lang.tag
            );
            assert!(seen.insert(lang.tag), "duplicate tag {}", lang.tag);
        }
    }

    #[test]
    fn project_visio_flag_matches_microsoft_footnote() {
        for lang in LANGUAGES {
            let unsupported = super::super::VISIO_PROJECT_UNSUPPORTED_LANGS.contains(&lang.tag);
            assert_eq!(!lang.project_visio, unsupported, "{}", lang.tag);
        }
    }

    #[test]
    fn common_languages_present() {
        for tag in ["zh-cn", "zh-tw", "en-us", "ja-jp", "de-de"] {
            assert!(LANGUAGES.iter().any(|l| l.tag == tag), "missing {tag}");
        }
    }

    #[test]
    fn display_and_names_are_nonempty() {
        for lang in LANGUAGES {
            for ui in crate::UiLanguage::ALL {
                assert!(
                    !lang.name.get(ui).is_empty(),
                    "{} missing {}",
                    lang.tag,
                    ui.code()
                );
            }
            assert!(!lang.native.is_empty(), "{} missing native", lang.tag);
            assert!(!lang.display(crate::UiLanguage::En).is_empty());
        }
    }
}
