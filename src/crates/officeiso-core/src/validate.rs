//! Selection validation rules V1-V9 (DESIGN 9.5).
//!
//! The rules are pure data: an [`Issue`] carries a rule code and a localized
//! message, ready for display. The UI calls [`validate`] whenever the user
//! moves forward or edits the activation settings.

use crate::LocalizedText;
use crate::manifest::{Architecture, IsoManifest};

/// One validation problem. `code` identifies the rule (V1..V9).
#[derive(Clone, Debug)]
pub struct Issue {
    pub code: ValidationCode,
    pub message: LocalizedText,
}

/// The nine rules from DESIGN 9.5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationCode {
    /// At least one product must be selected.
    V1,
    /// Every selected Office suite keeps at least one component.
    V2,
    /// A primary language must be set.
    V3,
    /// Visio/Project need at least one language they support.
    V4,
    /// Architecture is forced by the environment or the disc content.
    V5,
    /// KMS port, when given, is 1-65535.
    V6,
    /// Manual key format: five groups of five characters.
    V7,
    /// GVLK mode requires a KMS host.
    V8,
    /// License must be accepted before installing.
    V9,
}

/// The user's activation section, as typed (before parsing), so that V6/V7
/// can produce precise messages.
#[derive(Clone, Debug, Default)]
pub struct ActivationInput {
    /// Empty means "not configured".
    pub kms_host: String,
    /// Port as typed; empty means default (1688).
    pub kms_port_text: String,
    /// Key as typed in manual mode.
    pub manual_key_text: String,
    /// True when the user picked "use the GVLK from the disc" instead of a
    /// manual key.
    pub use_product_gvlk: bool,
}

/// Everything the rules look at. The installer fills it from the manifest,
/// its detection results and the user's selections.
pub struct SelectionContext<'a> {
    pub manifest: &'a IsoManifest,
    /// Selected product IDs, in UI order.
    pub selected_products: &'a [String],
    /// Per selected product: the component ids the user kept. Products
    /// absent from this list have no component selection (Visio/Project).
    pub included_components: &'a [(String, Vec<String>)],
    pub primary_language: Option<&'a str>,
    pub additional_languages: &'a [String],
    pub chosen_architecture: Option<Architecture>,
    /// Bitness of an installed Click-to-Run Office, from detection.
    pub installed_architecture: Option<Architecture>,
    /// True on ARM64 devices (only 64-bit Office runs under emulation).
    pub is_arm64: bool,
    pub activation: Option<&'a ActivationInput>,
    pub license_accepted: bool,
}

/// The only architecture the disc/environment allows, when forced.
pub fn forced_architecture(ctx: &SelectionContext<'_>) -> Option<Architecture> {
    if let Some(installed) = ctx.installed_architecture {
        return Some(installed);
    }
    if ctx.is_arm64 {
        return Some(Architecture::X64);
    }
    if ctx.manifest.office.architectures.len() == 1 {
        return Some(ctx.manifest.office.architectures[0]);
    }
    None
}

fn issue(code: ValidationCode, message: LocalizedText) -> Issue {
    Issue { code, message }
}

/// Runs every rule, returning all violated ones in code order.
pub fn validate(ctx: &SelectionContext<'_>) -> Vec<Issue> {
    let mut issues = Vec::new();

    // V1: at least one product.
    if ctx.selected_products.is_empty() {
        issues.push(issue(
            ValidationCode::V1,
            LocalizedText::new(
                "至少选择一个产品。",
                "Select at least one product.",
                "少なくとも 1 つの製品を選択してください。",
            ),
        ));
    }

    // V2: every selected Office suite keeps at least one component.
    for product_id in ctx.selected_products {
        let manifest_product = ctx
            .manifest
            .office
            .products
            .iter()
            .find(|p| &p.id == product_id);
        let manifest_product = match manifest_product {
            Some(p) => p,
            None => continue,
        };
        if manifest_product.components.is_empty() {
            continue; // Visio/Project have no component selection.
        }
        let kept = ctx
            .included_components
            .iter()
            .find(|(id, _)| id == product_id)
            .map(|(_, components)| components.len())
            .unwrap_or(0);
        if kept == 0 {
            issues.push(issue(
                ValidationCode::V2,
                LocalizedText::new(
                    "每个 Office 套件至少要保留一个组件。",
                    "Keep at least one component in every selected Office suite.",
                    "選択した各 Office スイートで、少なくとも 1 つのコンポーネントを残してください。",
                ),
            ));
            break; // One message is enough; the UI highlights all rows.
        }
    }

    // V3: a primary language must be set.
    let primary = ctx.primary_language;
    if primary.is_none() {
        issues.push(issue(
            ValidationCode::V3,
            LocalizedText::new(
                "必须指定主语言。",
                "A primary language is required.",
                "主言語を指定してください。",
            ),
        ));
    }

    // V4: Visio/Project need at least one language they support. The
    // generator drops unsupported languages, so an all-unsupported list
    // would silently produce a product with no language at all.
    for product_id in ctx.selected_products {
        let manifest_product = ctx
            .manifest
            .office
            .products
            .iter()
            .find(|p| &p.id == product_id);
        let Some(manifest_product) = manifest_product else {
            continue;
        };
        if manifest_product.unsupported_languages.is_empty() {
            continue;
        }
        let mut candidates: Vec<&str> = Vec::new();
        if let Some(primary) = primary {
            candidates.push(primary);
        }
        candidates.extend(ctx.additional_languages.iter().map(String::as_str));
        let supported = |tag: &str| {
            !manifest_product
                .unsupported_languages
                .iter()
                .any(|t| t.eq_ignore_ascii_case(tag))
        };
        if !candidates.iter().any(|tag| supported(tag)) {
            issues.push(issue(
                ValidationCode::V4,
                LocalizedText::new(
                    "所选产品不支持这些语言,请再选一种支持的语言。",
                    "The selected products do not support these languages; add a supported one.",
                    "選択した製品はこれらの言語に対応していません。対応する言語を追加してください。",
                ),
            ));
            break;
        }
    }

    // V5: architecture forced by environment/disc content.
    if let Some(forced) = forced_architecture(ctx) {
        match ctx.chosen_architecture {
            Some(chosen) if chosen != forced => {
                let (reason_zh, reason_en, reason_ja) = if ctx.installed_architecture.is_some() {
                    (
                        "系统上已安装的 Office 要求相同的位数。",
                        "The Office already installed requires the same bitness.",
                        "既にインストールされている Office と同じビット数を選ぶ必要があります。",
                    )
                } else if ctx.is_arm64 {
                    (
                        "ARM64 设备只能安装 64 位 Office。",
                        "ARM64 devices can only run 64-bit Office.",
                        "ARM64 デバイスでは 64 ビット版のみ実行できます。",
                    )
                } else {
                    (
                        "本光盘只包含这一种架构的安装文件。",
                        "This disc contains only this architecture.",
                        "このディスクにはこのアーキテクチャのみ収録されています。",
                    )
                };
                let _ = chosen;
                let _ = forced;
                issues.push(issue(
                    ValidationCode::V5,
                    LocalizedText::new(reason_zh, reason_en, reason_ja),
                ));
            }
            None => {
                // No choice yet: the UI must set the forced value before
                // continuing; treat as a rule violation so it cannot be missed.
                issues.push(issue(
                    ValidationCode::V5,
                    LocalizedText::new(
                        "必须选择架构。",
                        "An architecture must be selected.",
                        "アーキテクチャを選択してください。",
                    ),
                ));
            }
            _ => {}
        }
    } else if ctx.chosen_architecture.is_none() {
        issues.push(issue(
            ValidationCode::V5,
            LocalizedText::new(
                "必须选择架构。",
                "An architecture must be selected.",
                "アーキテクチャを選択してください。",
            ),
        ));
    }

    // V6..V8: activation section, only when filled in.
    if let Some(activation) = ctx.activation {
        let host_given = !activation.kms_host.trim().is_empty();
        if host_given {
            // V6: port is 1-65535 when provided.
            if !activation.kms_port_text.trim().is_empty() {
                match activation.kms_port_text.trim().parse::<u16>() {
                    Ok(0) => issues.push(issue(
                        ValidationCode::V6,
                        LocalizedText::new(
                            "端口必须是 1 到 65535 之间的整数。",
                            "The port must be an integer between 1 and 65535.",
                            "ポートは 1 から 65535 の整数で指定してください。",
                        ),
                    )),
                    Err(_) => issues.push(issue(
                        ValidationCode::V6,
                        LocalizedText::new(
                            "端口必须是 1 到 65535 之间的整数。",
                            "The port must be an integer between 1 and 65535.",
                            "ポートは 1 から 65535 の整数で指定してください。",
                        ),
                    )),
                    Ok(_) => {}
                }
            }
        }

        if activation.use_product_gvlk {
            // V8: GVLK mode needs a KMS host.
            if !host_given {
                issues.push(issue(
                    ValidationCode::V8,
                    LocalizedText::new(
                        "使用 GVLK 激活时必须填写 KMS 服务器地址。",
                        "A KMS host address is required for GVLK activation.",
                        "GVLK でのライセンス認証には KMS ホストのアドレスが必要です。",
                    ),
                ));
            }
        } else if !activation.manual_key_text.trim().is_empty() {
            // V7: manual key format 25 characters in five groups.
            if !valid_key_format(activation.manual_key_text.trim()) {
                issues.push(issue(
                    ValidationCode::V7,
                    LocalizedText::new(
                        "密钥格式应为 25 个字符,分五组,每组五个字符,用连字符分隔。",
                        "The key must be 25 characters in five dash-separated groups of five.",
                        "キーは 5 文字×5 グループをハイフンで区切った 25 文字で入力してください。",
                    ),
                ));
            }
        }
    }

    // V9: license acceptance gates the install button.
    if !ctx.license_accepted {
        issues.push(issue(
            ValidationCode::V9,
            LocalizedText::new(
                "请阅读并同意许可声明后再安装。",
                "Read and accept the license terms before installing.",
                "ライセンス条項を確認して同意してからインストールしてください。",
            ),
        ));
    }

    issues
}

/// Key shape: `XXXXX-XXXXX-XXXXX-XXXXX-XXXXX`, alphanumeric groups.
pub fn valid_key_format(key: &str) -> bool {
    let groups: Vec<&str> = key.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .all(|g| g.len() == 5 && g.chars().all(|c| c.is_ascii_alphanumeric()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{
        BuiltBy, LocalizedStrings, ManifestComponent, ManifestLanguage, ManifestProduct,
        OfficeManifest,
    };

    fn strings(same: &'static str) -> LocalizedStrings {
        LocalizedStrings::new(same, same, same)
    }

    fn manifest() -> IsoManifest {
        IsoManifest {
            schema: 1,
            built_by: BuiltBy {
                tool: "t".into(),
                version: "1".into(),
                at: "at".into(),
            },
            office: OfficeManifest {
                ltsc_year: 2024,
                channel: "PerpetualVL2024".into(),
                build: "16.0.17932.21140".into(),
                source: ".".into(),
                odt_version: "16.0.20527.20150".into(),
                architectures: vec![Architecture::X64, Architecture::X86],
                languages: vec![
                    ManifestLanguage {
                        tag: "zh-cn".into(),
                        names: strings("中文"),
                    },
                    ManifestLanguage {
                        tag: "en-us".into(),
                        names: strings("English"),
                    },
                    ManifestLanguage {
                        tag: "es-mx".into(),
                        names: strings("Spanish Mexico"),
                    },
                ],
                products: vec![
                    ManifestProduct {
                        id: "ProPlus2024Volume".into(),
                        gvlk: Some("XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB".into()),
                        default_selected: true,
                        names: strings("ProPlus"),
                        components: vec![
                            ManifestComponent {
                                id: "Word".into(),
                                default_installed: true,
                                names: strings("Word"),
                            },
                            ManifestComponent {
                                id: "Access".into(),
                                default_installed: true,
                                names: strings("Access"),
                            },
                        ],
                        unsupported_languages: vec![],
                    },
                    ManifestProduct {
                        id: "VisioPro2024Volume".into(),
                        gvlk: Some("B7TN8-FJ8V3-7QYCP-HQPMV-YY89G".into()),
                        default_selected: false,
                        names: strings("Visio"),
                        components: vec![],
                        unsupported_languages: vec!["es-mx".into()],
                    },
                ],
            },
        }
    }

    fn context<'a>(
        manifest: &'a IsoManifest,
        products: &'a [String],
        components: &'a [(String, Vec<String>)],
        primary: Option<&'a str>,
        additional: &'a [String],
        arch: Option<Architecture>,
    ) -> SelectionContext<'a> {
        SelectionContext {
            manifest,
            selected_products: products,
            included_components: components,
            primary_language: primary,
            additional_languages: additional,
            chosen_architecture: arch,
            installed_architecture: None,
            is_arm64: false,
            activation: None,
            license_accepted: true,
        }
    }

    fn codes(issues: &[Issue]) -> Vec<ValidationCode> {
        issues.iter().map(|i| i.code).collect()
    }

    #[test]
    fn clean_selection_passes_every_rule() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec!["en-us".to_string()];
        let issues = validate(&context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        ));
        assert!(issues.is_empty(), "unexpected issues: {:?}", codes(&issues));
    }

    #[test]
    fn v1_no_product_selected() {
        let m = manifest();
        let components: Vec<(String, Vec<String>)> = vec![];
        let additional: Vec<String> = vec![];
        let issues = validate(&context(
            &m,
            &[],
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        ));
        assert_eq!(codes(&issues), vec![ValidationCode::V1]);
    }

    #[test]
    fn v2_suite_without_components() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components: Vec<(String, Vec<String>)> = vec![];
        let additional: Vec<String> = vec![];
        let issues = validate(&context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        ));
        assert_eq!(codes(&issues), vec![ValidationCode::V2]);
    }

    #[test]
    fn v3_missing_primary_language() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];
        let issues = validate(&context(
            &m,
            &products,
            &components,
            None,
            &additional,
            Some(Architecture::X64),
        ));
        assert_eq!(codes(&issues), vec![ValidationCode::V3]);
    }

    #[test]
    fn v4_visio_with_only_unsupported_language() {
        let m = manifest();
        let products = vec!["VisioPro2024Volume".to_string()];
        let components: Vec<(String, Vec<String>)> = vec![];
        let additional: Vec<String> = vec!["es-mx".to_string()];
        let issues = validate(&context(
            &m,
            &products,
            &components,
            Some("es-mx"),
            &additional,
            Some(Architecture::X64),
        ));
        assert_eq!(codes(&issues), vec![ValidationCode::V4]);
    }

    #[test]
    fn v4_passes_when_any_supported_language_present() {
        let m = manifest();
        let products = vec!["VisioPro2024Volume".to_string()];
        let components: Vec<(String, Vec<String>)> = vec![];
        let additional: Vec<String> = vec!["es-mx".to_string()];
        let issues = validate(&context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        ));
        assert!(issues.is_empty());
    }

    #[test]
    fn v5_installed_office_forces_bitness() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X86),
        );
        ctx.installed_architecture = Some(Architecture::X64);
        let issues = validate(&ctx);
        assert_eq!(codes(&issues), vec![ValidationCode::V5]);
        assert_eq!(forced_architecture(&ctx), Some(Architecture::X64));
    }

    #[test]
    fn v5_arm64_forces_x64() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X86),
        );
        ctx.is_arm64 = true;
        let issues = validate(&ctx);
        assert_eq!(codes(&issues), vec![ValidationCode::V5]);
    }

    #[test]
    fn v5_disc_with_single_architecture() {
        let mut m = manifest();
        m.office.architectures = vec![Architecture::X64];
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];
        let ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X86),
        );
        assert_eq!(codes(&validate(&ctx)), vec![ValidationCode::V5]);
        // Choosing the only present architecture is fine.
        let ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        assert!(validate(&ctx).is_empty());
    }

    #[test]
    fn v6_invalid_port() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];
        let activation = ActivationInput {
            kms_host: "kms.example.com".into(),
            kms_port_text: "70000".into(),
            manual_key_text: String::new(),
            use_product_gvlk: true,
        };
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        ctx.activation = Some(&activation);
        assert_eq!(codes(&validate(&ctx)), vec![ValidationCode::V6]);
        // Zero is also rejected.
        let activation = ActivationInput {
            kms_host: "kms.example.com".into(),
            kms_port_text: "0".into(),
            manual_key_text: String::new(),
            use_product_gvlk: true,
        };
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        ctx.activation = Some(&activation);
        assert_eq!(codes(&validate(&ctx)), vec![ValidationCode::V6]);
    }

    #[test]
    fn v7_manual_key_format() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];
        let make_activation = |key: &str| ActivationInput {
            kms_host: String::new(),
            kms_port_text: String::new(),
            manual_key_text: key.to_string(),
            use_product_gvlk: false,
        };
        let good = make_activation("ABCDE-FGHIJ-KLMNO-PQRST-VWXYZ");
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        ctx.activation = Some(&good);
        assert!(validate(&ctx).is_empty(), "valid MAK passes");

        let bad = make_activation("ABCDE-FGHIJ-KLMNO-PQRST");
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        ctx.activation = Some(&bad);
        assert_eq!(codes(&validate(&ctx)), vec![ValidationCode::V7]);

        let lower = make_activation("abcde-fghij-klmno-pqrst-vwxyz");
        assert!(
            valid_key_format(&lower.manual_key_text),
            "lowercase alphanumeric allowed"
        );
    }

    #[test]
    fn v8_gvlk_requires_kms_host_but_mak_does_not() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];

        let gvlk_no_host = ActivationInput {
            kms_host: String::new(),
            kms_port_text: String::new(),
            manual_key_text: String::new(),
            use_product_gvlk: true,
        };
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        ctx.activation = Some(&gvlk_no_host);
        assert_eq!(codes(&validate(&ctx)), vec![ValidationCode::V8]);

        let mak_no_host = ActivationInput {
            kms_host: String::new(),
            kms_port_text: String::new(),
            manual_key_text: "ABCDE-FGHIJ-KLMNO-PQRST-VWXYZ".into(),
            use_product_gvlk: false,
        };
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        ctx.activation = Some(&mak_no_host);
        assert!(validate(&ctx).is_empty());
    }

    #[test]
    fn v9_license_gate() {
        let m = manifest();
        let products = vec!["ProPlus2024Volume".to_string()];
        let components = vec![("ProPlus2024Volume".to_string(), vec!["Word".to_string()])];
        let additional: Vec<String> = vec![];
        let mut ctx = context(
            &m,
            &products,
            &components,
            Some("zh-cn"),
            &additional,
            Some(Architecture::X64),
        );
        ctx.license_accepted = false;
        assert_eq!(codes(&validate(&ctx)), vec![ValidationCode::V9]);
    }

    #[test]
    fn messages_differ_per_language() {
        let m = manifest();
        let issues = validate(&context(&m, &[], &[], None, &[], None));
        let v1 = issues
            .iter()
            .find(|i| i.code == ValidationCode::V1)
            .expect("V1");
        assert!(v1.message.get(crate::UiLanguage::Zh).contains("产品"));
        assert!(v1.message.get(crate::UiLanguage::En).contains("product"));
        assert!(v1.message.get(crate::UiLanguage::Ja).contains("製品"));
    }
}
