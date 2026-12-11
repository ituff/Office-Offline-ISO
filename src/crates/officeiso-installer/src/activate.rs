//! Activation section (DESIGN 9.8): run the measured ospp.vbs sequence
//! (inpkey → sethst → act → dstatusall, remhst to undo) and surface the
//! raw output. Only the official script is used — no other activation
//! mechanism exists here (D-09).

use officeiso_core::manifest::IsoManifest;

/// The activation section as filled in on the confirm page.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub kms_host: String,
    pub kms_port_text: String,
    pub manual_key: String,
    /// True = use the catalog GVLK of each selected product.
    pub use_gvlk: bool,
}

impl Settings {
    /// The section is active when the user typed anything.
    pub fn is_configured(&self) -> bool {
        !self.kms_host.trim().is_empty() || !self.manual_key.trim().is_empty()
    }
}

/// One ospp.vbs invocation: the argument list plus a heading for the log.
pub struct OsppCommand {
    pub args: Vec<String>,
    pub heading: String,
}

/// Builds the command sequence from the settings and the selected products
/// (with their catalog GVLKs). Order is the measured-good sequence:
/// inpkey per key → sethst → setprt (only when non-default) → act → dstatusall.
pub fn commands(
    settings: &Settings,
    manifest: &IsoManifest,
    selected_products: &[String],
) -> Vec<OsppCommand> {
    let mut commands = Vec::new();
    if settings.use_gvlk {
        for product_id in selected_products {
            let Some(product) = manifest
                .office
                .products
                .iter()
                .find(|p| &p.id == product_id)
            else {
                continue;
            };
            if let Some(gvlk) = &product.gvlk {
                commands.push(OsppCommand {
                    args: vec![format!("/inpkey:{gvlk}")],
                    heading: format!("install GVLK for {product_id}"),
                });
            }
        }
    } else {
        let manual = settings.manual_key.trim().to_string();
        if !manual.is_empty() {
            commands.push(OsppCommand {
                args: vec![format!("/inpkey:{manual}")],
                heading: "install manual key".to_string(),
            });
        }
    }
    if !settings.kms_host.trim().is_empty() {
        commands.push(OsppCommand {
            args: vec![format!("/sethst:{}", settings.kms_host.trim())],
            heading: "set KMS host".to_string(),
        });
        let port = settings.kms_port_text.trim();
        if !port.is_empty() && port != "1688" {
            commands.push(OsppCommand {
                args: vec![format!("/setprt:{port}")],
                heading: "set KMS port".to_string(),
            });
        }
    }
    commands.push(OsppCommand {
        args: vec!["/act".to_string()],
        heading: "activate".to_string(),
    });
    commands.push(OsppCommand {
        args: vec!["/dstatusall".to_string()],
        heading: "license status".to_string(),
    });
    commands
}

/// Clear-KMS command list ("清除 KMS 设置" button, 9.8).
pub fn clear_commands() -> Vec<OsppCommand> {
    vec![
        OsppCommand {
            args: vec!["/remhst".to_string()],
            heading: "clear KMS host".to_string(),
        },
        OsppCommand {
            args: vec!["/dstatusall".to_string()],
            heading: "license status".to_string(),
        },
    ]
}

/// Runs one ospp command via `cscript //nologo`, decoding the pipe as
/// UTF-16 (`cmd /U`) so localized status text survives the codepage.
/// Returns (heading, exit code, decoded output lines).
pub fn run_one(
    ospp_path: &str,
    command: &OsppCommand,
    mut emit: impl FnMut(String),
) -> (String, i32, Vec<String>) {
    emit(format!("--- {} ---", command.heading));
    let output = std::process::Command::new("cmd")
        .args(["/U", "/C"])
        .arg("cscript")
        .arg("//nologo")
        .arg(ospp_path)
        .args(&command.args)
        .output();
    let mut lines = Vec::new();
    let code;
    match output {
        Ok(output) => {
            code = output.status.code().unwrap_or(-1);
            let raw = output.stdout;
            let text = decode_utf16_lossy(&raw);
            for line in text.lines() {
                if !line.trim().is_empty() {
                    lines.push(line.trim_end().to_string());
                    emit(line.trim_end().to_string());
                }
            }
        }
        Err(error) => {
            code = -1;
            let message = format!("launch failed: {error}");
            lines.push(message.clone());
            emit(message);
        }
    }
    (command.heading.clone(), code, lines)
}

/// Decodes `cmd /U` output: UTF-16LE when present, else lossy UTF-8.
fn decode_utf16_lossy(raw: &[u8]) -> String {
    // cmd /U pipes UTF-16LE; detect by the trailing NUL pattern of even
    // length with zero high bytes in ASCII ranges.
    if raw.len() >= 2
        && raw.len().is_multiple_of(2)
        && raw.iter().step_by(2).filter(|b| **b != 0).count() > 4
    {
        let units: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(raw).into_owned()
    }
}

/// Count of `---LICENSED---` blocks in a dstatusall output (0.8 measured:
/// unkeyed SKUs always show UNLICENSED/0xC004F014 — filter, don't scan).
#[allow(dead_code)] // used by the activation smoke run
pub fn licensed_count(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|l| l.contains("---LICENSED---"))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use officeiso_core::manifest::{
        BuiltBy, IsoManifest, LocalizedStrings, ManifestLanguage, ManifestProduct, OfficeManifest,
    };

    fn manifest() -> IsoManifest {
        let strings = |s: &'static str| LocalizedStrings::new(s, s, s);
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
                build: "16.0.1.0".into(),
                source: ".".into(),
                odt_version: "1".into(),
                architectures: vec![],
                languages: vec![ManifestLanguage {
                    tag: "en-us".into(),
                    names: strings("English"),
                }],
                products: vec![ManifestProduct {
                    id: "ProPlus2024Volume".into(),
                    gvlk: Some("XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB".into()),
                    default_selected: true,
                    names: strings("ProPlus"),
                    components: vec![],
                    unsupported_languages: vec![],
                }],
            },
        }
    }

    #[test]
    fn gvlk_mode_builds_measured_sequence() {
        let settings = Settings {
            kms_host: "kms.example.com".into(),
            kms_port_text: String::new(),
            manual_key: String::new(),
            use_gvlk: true,
        };
        let built = commands(&settings, &manifest(), &["ProPlus2024Volume".to_string()]);
        let heads: Vec<&str> = built.iter().map(|c| c.heading.as_str()).collect();
        assert_eq!(
            heads,
            [
                "install GVLK for ProPlus2024Volume",
                "set KMS host",
                "activate",
                "license status"
            ]
        );
        assert_eq!(built[0].args[0], "/inpkey:XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB");
        assert!(
            built
                .iter()
                .all(|c| !c.args.iter().any(|a| a.contains("kms.03k")))
        );
    }

    #[test]
    fn manual_mak_skips_host_and_gvlk() {
        let settings = Settings {
            kms_host: String::new(),
            kms_port_text: String::new(),
            manual_key: "ABCDE-FGHIJ-KLMNO-PQRST-VWXYZ".into(),
            use_gvlk: false,
        };
        let built = commands(&settings, &manifest(), &["ProPlus2024Volume".to_string()]);
        assert_eq!(built.len(), 3, "inpkey + act + dstatus only");
        assert!(built[0].args[0].contains("ABCDE"));
    }

    #[test]
    fn non_default_port_is_set() {
        let settings = Settings {
            kms_host: "kms.example.com".into(),
            kms_port_text: "1689".into(),
            manual_key: String::new(),
            use_gvlk: true,
        };
        let built = commands(&settings, &manifest(), &["ProPlus2024Volume".to_string()]);
        assert!(
            built
                .iter()
                .any(|c| c.args.first() == Some(&"/setprt:1689".to_string()))
        );
        // Default port is NOT written.
        let settings = Settings {
            kms_port_text: "1688".into(),
            ..settings
        };
        let second = commands(&settings, &manifest(), &["ProPlus2024Volume".to_string()]);
        assert!(
            !second
                .iter()
                .any(|c| c.args.first().is_some_and(|a| a.starts_with("/setprt")))
        );
    }

    #[test]
    fn licensed_counter() {
        let lines = vec![
            "LICENSE STATUS:  ---LICENSED---".to_string(),
            "LICENSE STATUS:  ---UNLICENSED---".to_string(),
            "LICENSE STATUS:  ---LICENSED---".to_string(),
        ];
        assert_eq!(licensed_count(&lines), 2);
    }
}
