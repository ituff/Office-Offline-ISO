//! Install execution (DESIGN 9.6/9.7): build the `/configure` plan from the
//! wizard selections, write the configuration into the run directory, run
//! `setup.exe /configure` from the disc root and report the exit code.
//! One call installs every selected product (D-08).

use officeiso_core::manifest::{Architecture, IsoManifest};
use officeiso_core::odt_config::{InstallInput, InstallProduct};

/// Everything needed to run one install, harvested from the wizard.
pub struct InstallRequest {
    pub architecture: Architecture,
    pub channel: String,
    pub version: String,
    /// Disc root (where setup.exe lives) — the installer's own directory.
    pub source_path: String,
    pub products: Vec<InstallProduct>,
    pub remove_msi: bool,
    pub force_app_shutdown: bool,
}

/// Builds the request from the manifest + wizard selections.
///
/// `selected_products` in display order; `included_components` maps each
/// selected suite to the kept component ids (everything else in the
/// manifest list becomes `ExcludeApp`); `primary_language` first in every
/// product language list; Visio/Project drop unsupported languages per the
/// manifest.
#[allow(clippy::too_many_arguments)] // one call site, a struct would just add noise
pub fn build_request(
    manifest: &IsoManifest,
    source_path: &str,
    selected_products: &[String],
    included_components: &[(String, Vec<String>)],
    primary_language: &str,
    additional_languages: &[String],
    architecture: Architecture,
    remove_msi: bool,
    force_app_shutdown: bool,
) -> InstallRequest {
    let products = selected_products
        .iter()
        .filter_map(|selected| manifest.office.products.iter().find(|p| &p.id == selected))
        .map(|product| {
            let kept = included_components
                .iter()
                .find(|(id, _)| id == &product.id)
                .map(|(_, components)| components.clone())
                .unwrap_or_default();
            let exclude: Vec<String> = product
                .components
                .iter()
                .filter(|c| !kept.contains(&c.id))
                .map(|c| c.id.clone())
                .collect();
            let mut languages = vec![primary_language.to_string()];
            for language in additional_languages {
                if !languages.iter().any(|l| l.eq_ignore_ascii_case(language)) {
                    languages.push(language.clone());
                }
            }
            InstallProduct {
                id: product.id.clone(),
                exclude_app_ids: exclude,
                languages,
                unsupported_languages: product.unsupported_languages.clone(),
            }
        })
        .collect();
    InstallRequest {
        architecture,
        channel: manifest.office.channel.clone(),
        version: manifest.office.build.clone(),
        source_path: source_path.to_string(),
        products,
        remove_msi,
        force_app_shutdown,
    }
}

/// Renders the ODT configuration and writes it into the run directory.
/// Returns the config path.
pub fn write_config(request: &InstallRequest) -> std::io::Result<std::path::PathBuf> {
    let input = InstallInput {
        architecture: request.architecture,
        channel: &request.channel,
        version: &request.version,
        source_path: &request.source_path,
        products: &request.products,
        remove_msi: request.remove_msi,
        force_app_shutdown: request.force_app_shutdown,
    };
    let xml = officeiso_core::odt_config::install_config_xml(&input);
    let path = crate::log::run_dir().join("install.xml");
    std::fs::write(&path, &xml)?;
    crate::log::line(&format!(
        "install config written ({} B): {}",
        xml.len(),
        path.display()
    ));
    crate::log::line(&format!("install config:\r\n{xml}"));
    Ok(path)
}

/// Runs `setup.exe /configure` synchronously; call from a background task.
/// Returns the ODT exit code (0 = success, DESIGN 9.7).
pub fn execute(request: &InstallRequest, config_path: &std::path::Path) -> u32 {
    let setup = std::path::Path::new(&request.source_path).join("setup.exe");
    crate::log::line(&format!(
        "running {} /configure {} (cwd {})",
        setup.display(),
        config_path.display(),
        request.source_path
    ));
    let status = std::process::Command::new(&setup)
        .arg("/configure")
        .arg(config_path)
        .current_dir(&request.source_path)
        .status();
    match status {
        Ok(status) => {
            let code = status.code().unwrap_or(-1).max(0) as u32;
            crate::log::line(&format!("setup exited with {code}"));
            code
        }
        Err(error) => {
            crate::log::line(&format!("setup launch failed: {error}"));
            u32::MAX // launch failure: report as generic error
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> IsoManifest {
        // Minimal manifest shaped like the generated one.
        use officeiso_core::manifest::{
            BuiltBy, LocalizedStrings, ManifestComponent, ManifestLanguage, ManifestProduct,
            OfficeManifest,
        };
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
                ],
                products: vec![
                    ManifestProduct {
                        id: "ProPlus2024Volume".into(),
                        gvlk: None,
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
                            ManifestComponent {
                                id: "Lync".into(),
                                default_installed: false,
                                names: strings("SfB"),
                            },
                        ],
                        unsupported_languages: vec![],
                    },
                    ManifestProduct {
                        id: "ProjectPro2024Volume".into(),
                        gvlk: None,
                        default_selected: false,
                        names: strings("Project"),
                        components: vec![],
                        unsupported_languages: vec!["en-gb".into()],
                    },
                ],
            },
        }
    }

    #[test]
    fn request_maps_selections_to_plan() {
        let m = manifest();
        let request = build_request(
            &m,
            "E:\\",
            &[
                "ProPlus2024Volume".to_string(),
                "ProjectPro2024Volume".to_string(),
            ],
            &[("ProPlus2024Volume".to_string(), vec!["Word".to_string()])],
            "zh-cn",
            &["en-us".to_string(), "en-gb".to_string()],
            Architecture::X64,
            true,
            false,
        );
        assert_eq!(request.products.len(), 2);
        let proplus = &request.products[0];
        // Access kept out of the kept-list becomes ExcludeApp; Lync too.
        assert_eq!(proplus.exclude_app_ids, ["Access", "Lync"]);
        // Primary first; en-gb passes through (ProPlus has no restrictions;
        // only Project/Visio filter it via unsupported_languages).
        assert_eq!(proplus.languages, ["zh-cn", "en-us", "en-gb"]);
        let project = &request.products[1];
        assert_eq!(project.exclude_app_ids, Vec::<String>::new());
        // Filtering is the generator's job (covered in odt_config tests):
        // build_request carries the full list plus the unsupported markers.
        assert_eq!(project.languages, ["zh-cn", "en-us", "en-gb"]);
        assert!(request.remove_msi);
        assert!(!request.force_app_shutdown);
    }

    #[test]
    fn written_config_has_single_display() {
        let m = manifest();
        let request = build_request(
            &m,
            "E:\\",
            &["ProPlus2024Volume".to_string()],
            &[(
                "ProPlus2024Volume".to_string(),
                vec!["Word".to_string(), "Access".to_string()],
            )],
            "zh-cn",
            &[],
            Architecture::X64,
            false,
            false,
        );
        let path = write_config(&request).expect("write config");
        let xml = std::fs::read_to_string(&path).expect("read config");
        assert_eq!(xml.matches("<Display").count(), 1);
        assert!(xml.contains("<ExcludeApp ID=\"Lync\"/>"));
        assert!(xml.contains("SourcePath=\"E:\\\""));
    }
}
