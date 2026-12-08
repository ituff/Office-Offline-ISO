//! The ISO manifest (`manifest.xml`): generation and parsing.
//!
//! The manifest is the installer's single source of truth (design D-07):
//! it describes the LTSC version, build, architectures, languages and the
//! products shown in the installer UI. Format reference: DESIGN.md section 6.

use crate::UiLanguage;
use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event, attributes::Attribute};
use quick_xml::reader::Reader;
use std::fmt;

/// Schema version this crate generates.
pub const SCHEMA_VERSION: u32 = 1;
/// Highest schema version this crate understands. The installer refuses
/// manifests above it and asks the user to rebuild the ISO.
pub const MAX_KNOWN_SCHEMA: u32 = 1;

/// Owned localized strings (runtime data, unlike catalog [`crate::LocalizedText`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalizedStrings {
    pub zh: String,
    pub en: String,
    pub ja: String,
}

impl LocalizedStrings {
    pub fn new(zh: impl Into<String>, en: impl Into<String>, ja: impl Into<String>) -> Self {
        Self {
            zh: zh.into(),
            en: en.into(),
            ja: ja.into(),
        }
    }

    /// Text for a UI language, falling back to English, then to any
    /// non-empty entry.
    pub fn get(&self, lang: UiLanguage) -> &str {
        match lang {
            UiLanguage::Zh | UiLanguage::ZhTw if !self.zh.is_empty() => &self.zh,
            UiLanguage::Ja if !self.ja.is_empty() => &self.ja,
            _ if !self.en.is_empty() => &self.en,
            UiLanguage::Zh | UiLanguage::ZhTw if !self.zh.is_empty() => &self.zh,
            UiLanguage::Ja if !self.ja.is_empty() => &self.ja,
            _ => "",
        }
    }
}

/// Tool identity written by the builder, shown on the installer About page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltBy {
    pub tool: String,
    pub version: String,
    /// RFC 3339 timestamp of the build.
    pub at: String,
}

/// One architecture present in the ISO.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Architecture {
    X64,
    X86,
}

impl Architecture {
    pub const fn id(self) -> &'static str {
        match self {
            Architecture::X64 => "x64",
            Architecture::X86 => "x86",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "x64" => Some(Architecture::X64),
            "x86" => Some(Architecture::X86),
            _ => None,
        }
    }
}

/// A language shipped in the ISO, in manifest (display) order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestLanguage {
    /// ODT language tag, e.g. `zh-cn`.
    pub tag: String,
    pub names: LocalizedStrings,
}

/// A component of a product shown in the installer UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestComponent {
    /// `ExcludeApp` identifier, e.g. `Word`.
    pub id: String,
    /// Whether the component is preselected in the installer. XML default: `true`.
    pub default_installed: bool,
    pub names: LocalizedStrings,
}

/// A product shown in the installer UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestProduct {
    /// ODT product ID, e.g. `ProPlus2024Volume`.
    pub id: String,
    /// GVLK offered by the activation UI. Optional.
    pub gvlk: Option<String>,
    /// Whether the product is preselected in the installer. XML default: `false`.
    pub default_selected: bool,
    pub names: LocalizedStrings,
    pub components: Vec<ManifestComponent>,
    /// Language tags this product does not support (Visio/Project).
    pub unsupported_languages: Vec<String>,
}

/// The `Office` section: what this disc contains.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfficeManifest {
    /// LTSC year, e.g. `2024`.
    pub ltsc_year: u16,
    /// Update channel, e.g. `PerpetualVL2024`.
    pub channel: String,
    /// Build written into the install configuration `Version` attribute.
    pub build: String,
    /// Directory holding ODT, relative to the ISO root (`.` for one version).
    pub source: String,
    /// ODT version used to build the ISO.
    pub odt_version: String,
    pub architectures: Vec<Architecture>,
    pub languages: Vec<ManifestLanguage>,
    pub products: Vec<ManifestProduct>,
}

/// The whole manifest document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IsoManifest {
    pub schema: u32,
    pub built_by: BuiltBy,
    pub office: OfficeManifest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    /// Malformed XML, with byte offset.
    Xml(String, u64),
    /// `schema` above [`MAX_KNOWN_SCHEMA`]: the ISO was made by a newer tool.
    UnsupportedSchema { found: u32, known: u32 },
    MissingElement {
        parent: &'static str,
        element: &'static str,
    },
    MissingAttribute {
        element: &'static str,
        attribute: &'static str,
    },
    /// An attribute or element value is not recognized.
    InvalidValue {
        element: String,
        attribute: String,
        value: String,
    },
    /// A required localized name is absent.
    MissingName { element: String },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::Xml(msg, pos) => write!(f, "XML error at byte {pos}: {msg}"),
            ManifestError::UnsupportedSchema { found, known } => {
                write!(
                    f,
                    "manifest schema {found} is above the supported version {known}"
                )
            }
            ManifestError::MissingElement { parent, element } => {
                write!(f, "missing <{element}> inside <{parent}>")
            }
            ManifestError::MissingAttribute { element, attribute } => {
                write!(f, "<{element}> is missing the '{attribute}' attribute")
            }
            ManifestError::InvalidValue {
                element,
                attribute,
                value,
            } => {
                write!(f, "<{element}> has an invalid {attribute}='{value}'")
            }
            ManifestError::MissingName { element } => {
                write!(f, "<{element}> has no Name entries")
            }
        }
    }
}

impl std::error::Error for ManifestError {}

/// Builds a manifest for one ISO from raw fields (builder side).
pub struct ManifestInput<'a> {
    pub tool: &'a str,
    pub tool_version: &'a str,
    pub built_at: &'a str, // RFC 3339
    pub ltsc_year: u16,
    pub channel: &'a str,
    pub build: &'a str,
    pub source: &'a str,
    pub odt_version: &'a str,
    pub architectures: &'a [Architecture],
    /// `(tag, LocalizedText)` in display order.
    pub languages: &'a [(String, crate::LocalizedText)],
    /// `(product_id, gvlk, default_selected, LocalizedText, components,
    /// unsupported language tags)` in display order.
    pub products: &'a [ProductInput<'a>],
}

/// A product row handed to [`generate`].
pub struct ProductInput<'a> {
    pub id: &'a str,
    pub gvlk: Option<&'a str>,
    pub default_selected: bool,
    pub names: crate::LocalizedText,
    /// `(component_id, default_installed, LocalizedText)`.
    pub components: &'a [(String, bool, crate::LocalizedText)],
    pub unsupported_languages: &'a [String],
}

/// Renders the manifest as pretty-printed UTF-8 XML.
pub fn generate(input: &ManifestInput<'_>) -> String {
    let mut out = Vec::new();
    let mut w = Writer::new_with_indent(&mut out, b' ', 2);
    use quick_xml::events::BytesDecl;
    w.write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))
        .expect("write to Vec");

    let mut root = BytesStart::new("OfficeIsoManifest");
    root.push_attribute(("schema", SCHEMA_VERSION.to_string().as_str()));
    w.write_event(Event::Start(root)).expect("write to Vec");

    let mut built = BytesStart::new("BuiltBy");
    built.push_attribute(("tool", input.tool));
    built.push_attribute(("version", input.tool_version));
    built.push_attribute(("at", input.built_at));
    w.write_event(Event::Empty(built)).expect("write to Vec");

    let mut office = BytesStart::new("Office");
    office.push_attribute(("ltsc", input.ltsc_year.to_string().as_str()));
    office.push_attribute(("channel", input.channel));
    office.push_attribute(("build", input.build));
    office.push_attribute(("source", input.source));
    office.push_attribute(("odtVersion", input.odt_version));
    w.write_event(Event::Start(office)).expect("write to Vec");

    w.write_event(Event::Start(BytesStart::new("Architectures")))
        .expect("write to Vec");
    for arch in input.architectures {
        let mut el = BytesStart::new("Arch");
        el.push_attribute(("id", arch.id()));
        w.write_event(Event::Empty(el)).expect("write to Vec");
    }
    w.write_event(Event::End(BytesEnd::new("Architectures")))
        .expect("write to Vec");

    w.write_event(Event::Start(BytesStart::new("Languages")))
        .expect("write to Vec");
    for (tag, names) in input.languages {
        let mut el = BytesStart::new("Language");
        el.push_attribute(("id", tag.as_str()));
        w.write_event(Event::Start(el)).expect("write to Vec");
        write_names(&mut w, names);
        w.write_event(Event::End(BytesEnd::new("Language")))
            .expect("write to Vec");
    }
    w.write_event(Event::End(BytesEnd::new("Languages")))
        .expect("write to Vec");

    w.write_event(Event::Start(BytesStart::new("Products")))
        .expect("write to Vec");
    for product in input.products {
        let mut el = BytesStart::new("Product");
        el.push_attribute(("id", product.id));
        if let Some(gvlk) = product.gvlk {
            el.push_attribute(("gvlk", gvlk));
        }
        el.push_attribute((
            "default",
            if product.default_selected {
                "true"
            } else {
                "false"
            },
        ));
        w.write_event(Event::Start(el)).expect("write to Vec");
        write_names(&mut w, &product.names);
        if !product.components.is_empty() {
            w.write_event(Event::Start(BytesStart::new("Components")))
                .expect("write to Vec");
            for (id, default_installed, names) in product.components {
                let mut comp = BytesStart::new("Component");
                comp.push_attribute(("id", id.as_str()));
                comp.push_attribute(("default", if *default_installed { "true" } else { "false" }));
                w.write_event(Event::Start(comp)).expect("write to Vec");
                write_names(&mut w, names);
                w.write_event(Event::End(BytesEnd::new("Component")))
                    .expect("write to Vec");
            }
            w.write_event(Event::End(BytesEnd::new("Components")))
                .expect("write to Vec");
        }
        if !product.unsupported_languages.is_empty() {
            w.write_event(Event::Start(BytesStart::new("UnsupportedLanguages")))
                .expect("write to Vec");
            for tag in product.unsupported_languages {
                let mut lang = BytesStart::new("Language");
                lang.push_attribute(("id", tag.as_str()));
                w.write_event(Event::Empty(lang)).expect("write to Vec");
            }
            w.write_event(Event::End(BytesEnd::new("UnsupportedLanguages")))
                .expect("write to Vec");
        }
        w.write_event(Event::End(BytesEnd::new("Product")))
            .expect("write to Vec");
    }
    w.write_event(Event::End(BytesEnd::new("Products")))
        .expect("write to Vec");

    w.write_event(Event::End(BytesEnd::new("Office")))
        .expect("write to Vec");
    w.write_event(Event::End(BytesEnd::new("OfficeIsoManifest")))
        .expect("write to Vec");

    String::from_utf8(out).expect("XML writer output is UTF-8")
}

fn write_names(w: &mut Writer<&mut Vec<u8>>, names: &crate::LocalizedText) {
    // Fixed at the three document languages: the ISO format is defined that
    // way and older installers parse exactly this set (DESIGN 6.2).
    for lang in UiLanguage::MANIFEST {
        let mut el = BytesStart::new("Name");
        el.push_attribute(("lang", lang.code()));
        w.write_event(Event::Start(el)).expect("write to Vec");
        w.write_event(Event::Text(BytesText::new(names.get(lang))))
            .expect("write to Vec");
        w.write_event(Event::End(BytesEnd::new("Name")))
            .expect("write to Vec");
    }
}

/// Parses manifest XML, validating the schema and required fields.
pub fn parse(xml: &str) -> Result<IsoManifest, ManifestError> {
    let mut reader = Reader::from_str(xml);
    let config = reader.config_mut();
    config.trim_text_start = true;
    config.trim_text_end = true;

    let mut built_by: Option<BuiltBy> = None;
    let mut office: Option<OfficeManifest> = None;
    let mut schema: Option<u32> = None;

    // Parser state stack: which container we are inside.
    let mut in_office = false;
    let mut in_architectures = false;
    let mut in_languages = false;
    let mut in_products = false;
    let mut current_language: Option<ManifestLanguage> = None;
    let mut current_product: Option<ManifestProduct> = None;
    let mut current_components: Option<Vec<ManifestComponent>> = None;
    let mut current_component: Option<ManifestComponent> = None;
    let mut current_unsupported: Option<Vec<String>> = None;
    // Collect text of <Name lang=".."> inside the innermost element.
    let mut name_capture: Option<(UiLanguage, String)> = None;

    loop {
        let event = reader
            .read_event()
            .map_err(|e| ManifestError::Xml(e.to_string(), reader.buffer_position()))?;
        match event {
            Event::Start(ref el) => match el.name().as_ref() {
                b"OfficeIsoManifest" => {
                    let schema_raw =
                        parse_u32_attr(el.attributes(), "schema", "OfficeIsoManifest", &reader)?;
                    let schema_value = schema_raw.ok_or(ManifestError::MissingAttribute {
                        element: "OfficeIsoManifest",
                        attribute: "schema",
                    })?;
                    schema = Some(schema_value);
                }
                b"BuiltBy" => {
                    built_by = Some(BuiltBy {
                        tool: attr(el, "tool", &reader)?.unwrap_or_default(),
                        version: attr(el, "version", &reader)?.unwrap_or_default(),
                        at: attr(el, "at", &reader)?.unwrap_or_default(),
                    });
                }
                b"Office" => {
                    in_office = true;
                    let ltsc_raw = attr(el, "ltsc", &reader)?.unwrap_or_default();
                    let ltsc_year = ltsc_raw
                        .parse::<u32>()
                        .ok()
                        .and_then(|v| u16::try_from(v).ok())
                        .ok_or_else(|| ManifestError::InvalidValue {
                            element: "Office".into(),
                            attribute: "ltsc".into(),
                            value: ltsc_raw,
                        })?;
                    office = Some(OfficeManifest {
                        ltsc_year,
                        channel: attr(el, "channel", &reader)?.unwrap_or_default(),
                        build: attr(el, "build", &reader)?.unwrap_or_default(),
                        source: attr(el, "source", &reader)?.unwrap_or_default(),
                        odt_version: attr(el, "odtVersion", &reader)?.unwrap_or_default(),
                        architectures: Vec::new(),
                        languages: Vec::new(),
                        products: Vec::new(),
                    });
                }
                b"Architectures" if in_office => in_architectures = true,
                b"Languages" if in_office => in_languages = true,
                b"Products" if in_office => in_products = true,
                b"Arch" if in_architectures => {
                    let id = attr(el, "id", &reader)?.unwrap_or_default();
                    let arch =
                        Architecture::from_id(&id).ok_or_else(|| ManifestError::InvalidValue {
                            element: "Arch".into(),
                            attribute: "id".into(),
                            value: id.clone(),
                        })?;
                    if let Some(office) = office.as_mut() {
                        office.architectures.push(arch);
                    }
                }
                b"Language" if in_languages => {
                    let tag = attr(el, "id", &reader)?.unwrap_or_default();
                    current_language = Some(ManifestLanguage {
                        tag,
                        names: LocalizedStrings::default(),
                    });
                }
                b"Language" if in_products => {
                    // Inside UnsupportedLanguages: entries carry only id.
                    let tag = attr(el, "id", &reader)?.unwrap_or_default();
                    if let Some(list) = current_unsupported.as_mut() {
                        list.push(tag);
                    }
                }
                b"Products" => {}
                b"Product" if in_products => {
                    let default_raw =
                        attr(el, "default", &reader)?.unwrap_or_else(|| "false".into());
                    current_product = Some(ManifestProduct {
                        id: attr(el, "id", &reader)?.unwrap_or_default(),
                        gvlk: attr(el, "gvlk", &reader)?,
                        default_selected: parse_bool(&default_raw).ok_or_else(|| {
                            ManifestError::InvalidValue {
                                element: "Product".into(),
                                attribute: "default".into(),
                                value: default_raw,
                            }
                        })?,
                        names: LocalizedStrings::default(),
                        components: Vec::new(),
                        unsupported_languages: Vec::new(),
                    });
                }
                b"Components" => current_components = Some(Vec::new()),
                b"Component" => {
                    let default_raw =
                        attr(el, "default", &reader)?.unwrap_or_else(|| "true".into());
                    current_component = Some(ManifestComponent {
                        id: attr(el, "id", &reader)?.unwrap_or_default(),
                        default_installed: parse_bool(&default_raw).ok_or_else(|| {
                            ManifestError::InvalidValue {
                                element: "Component".into(),
                                attribute: "default".into(),
                                value: default_raw,
                            }
                        })?,
                        names: LocalizedStrings::default(),
                    });
                }
                b"UnsupportedLanguages" => {
                    current_unsupported = Some(Vec::new());
                }
                b"Name" => {
                    let lang_raw = attr(el, "lang", &reader)?.unwrap_or_default();
                    // Only the three document languages are valid here; a UI
                    // language such as `de` has nowhere to be stored.
                    let lang = UiLanguage::from_code(&lang_raw)
                        .filter(|lang| UiLanguage::MANIFEST.contains(lang))
                        .ok_or_else(|| ManifestError::InvalidValue {
                            element: "Name".into(),
                            attribute: "lang".into(),
                            value: lang_raw,
                        })?;
                    name_capture = Some((lang, String::new()));
                }
                other => {
                    // Unknown elements are ignored for forward compatibility
                    // within the same schema version.
                    let _ = other;
                }
            },
            Event::Empty(ref el) => match el.name().as_ref() {
                b"BuiltBy" => {
                    built_by = Some(BuiltBy {
                        tool: attr(el, "tool", &reader)?.unwrap_or_default(),
                        version: attr(el, "version", &reader)?.unwrap_or_default(),
                        at: attr(el, "at", &reader)?.unwrap_or_default(),
                    });
                }
                b"Arch" if in_architectures => {
                    let id = attr(el, "id", &reader)?.unwrap_or_default();
                    let arch =
                        Architecture::from_id(&id).ok_or_else(|| ManifestError::InvalidValue {
                            element: "Arch".into(),
                            attribute: "id".into(),
                            value: id.clone(),
                        })?;
                    if let Some(office) = office.as_mut() {
                        office.architectures.push(arch);
                    }
                }
                b"Language" if in_products => {
                    let tag = attr(el, "id", &reader)?.unwrap_or_default();
                    if let Some(list) = current_unsupported.as_mut() {
                        list.push(tag);
                    }
                }
                _ => {}
            },
            Event::Text(t) => {
                if let Some((_, buf)) = name_capture.as_mut() {
                    let text = t
                        .unescape()
                        .map_err(|e| ManifestError::Xml(e.to_string(), reader.buffer_position()))?;
                    buf.push_str(&text);
                }
            }
            Event::End(ref el) => match el.name().as_ref() {
                b"Name" => {
                    if let (Some((lang, text)), Some(names)) = (
                        name_capture.take(),
                        current_names_target(
                            &mut current_language,
                            &mut current_component,
                            &mut current_product,
                        ),
                    ) {
                        set_name(names, lang, text);
                    }
                }
                b"Language" if in_languages => {
                    if let (Some(lang), Some(office)) = (current_language.take(), office.as_mut()) {
                        office.languages.push(lang);
                    }
                }
                b"Component" => {
                    if let (Some(component), Some(list)) =
                        (current_component.take(), current_components.as_mut())
                    {
                        list.push(component);
                    }
                }
                b"Components" => {
                    if let (Some(components), Some(product)) =
                        (current_components.take(), current_product.as_mut())
                    {
                        product.components = components;
                    }
                }
                b"UnsupportedLanguages" => {
                    if let (Some(tags), Some(product)) =
                        (current_unsupported.take(), current_product.as_mut())
                    {
                        product.unsupported_languages = tags;
                    }
                }
                b"Product" if in_products => {
                    if let (Some(product), Some(office)) = (current_product.take(), office.as_mut())
                    {
                        office.products.push(product);
                    }
                }
                b"Office" => in_office = false,
                b"Architectures" => in_architectures = false,
                b"Languages" if in_languages => in_languages = false,
                b"Products" if in_products => in_products = false,
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }

    let schema = schema.ok_or(ManifestError::MissingAttribute {
        element: "OfficeIsoManifest",
        attribute: "schema",
    })?;
    if schema > MAX_KNOWN_SCHEMA {
        return Err(ManifestError::UnsupportedSchema {
            found: schema,
            known: MAX_KNOWN_SCHEMA,
        });
    }
    let built_by = built_by.ok_or(ManifestError::MissingElement {
        parent: "OfficeIsoManifest",
        element: "BuiltBy",
    })?;
    let office = office.ok_or(ManifestError::MissingElement {
        parent: "OfficeIsoManifest",
        element: "Office",
    })?;
    if office.architectures.is_empty() {
        return Err(ManifestError::MissingElement {
            parent: "Office",
            element: "Architectures",
        });
    }
    if office.languages.is_empty() {
        return Err(ManifestError::MissingElement {
            parent: "Office",
            element: "Languages",
        });
    }
    if office.products.is_empty() {
        return Err(ManifestError::MissingElement {
            parent: "Office",
            element: "Products",
        });
    }
    for language in &office.languages {
        if language.tag.is_empty() || language.names.get(UiLanguage::En).is_empty() {
            return Err(ManifestError::MissingName {
                element: format!("Language {}", language.tag),
            });
        }
    }
    for product in &office.products {
        if product.id.is_empty() || product.names.get(UiLanguage::En).is_empty() {
            return Err(ManifestError::MissingName {
                element: format!("Product {}", product.id),
            });
        }
    }
    Ok(IsoManifest {
        schema,
        built_by,
        office,
    })
}

/// Returns the name holder of the innermost open element that owns names.
fn current_names_target<'a>(
    language: &'a mut Option<ManifestLanguage>,
    component: &'a mut Option<ManifestComponent>,
    product: &'a mut Option<ManifestProduct>,
) -> Option<&'a mut LocalizedStrings> {
    if let Some(component) = component.as_mut() {
        return Some(&mut component.names);
    }
    if let Some(language) = language.as_mut() {
        return Some(&mut language.names);
    }
    if let Some(product) = product.as_mut() {
        return Some(&mut product.names);
    }
    None
}

fn set_name(names: &mut LocalizedStrings, lang: UiLanguage, text: String) {
    // The manifest format carries three languages; a `Name lang="de"` from a
    // hand-edited file is ignored rather than widening the struct.
    match lang {
        UiLanguage::Zh | UiLanguage::ZhTw => names.zh = text,
        UiLanguage::En => names.en = text,
        UiLanguage::Ja => names.ja = text,
        _ => {}
    }
}

fn parse_bool(raw: &str) -> Option<bool> {
    match raw {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn attr(
    el: &BytesStart<'_>,
    name: &'static str,
    reader: &Reader<&[u8]>,
) -> Result<Option<String>, ManifestError> {
    for result in el.attributes() {
        let attribute: Attribute =
            result.map_err(|e| ManifestError::Xml(e.to_string(), reader.buffer_position()))?;
        if attribute.key.as_ref() == name.as_bytes() {
            let value = attribute
                .decode_and_unescape_value(reader.decoder())
                .map_err(|e| ManifestError::Xml(e.to_string(), reader.buffer_position()))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

fn parse_u32_attr(
    attributes: quick_xml::events::attributes::Attributes<'_>,
    name: &'static str,
    element: &'static str,
    reader: &Reader<&[u8]>,
) -> Result<Option<u32>, ManifestError> {
    for result in attributes {
        let attribute: Attribute =
            result.map_err(|e| ManifestError::Xml(e.to_string(), reader.buffer_position()))?;
        if attribute.key.as_ref() == name.as_bytes() {
            let value = attribute
                .decode_and_unescape_value(reader.decoder())
                .map_err(|e| ManifestError::Xml(e.to_string(), reader.buffer_position()))?;
            let parsed: u32 = value.parse().map_err(|_| ManifestError::InvalidValue {
                element: element.to_string(),
                attribute: name.to_string(),
                value: value.into_owned(),
            })?;
            return Ok(Some(parsed));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    fn sample_xml() -> String {
        let archs = [Architecture::X64, Architecture::X86];
        let languages: Vec<(String, crate::LocalizedText)> = [
            ("zh-cn", catalog::languages::LANGUAGES[13].name),
            ("en-us", catalog::languages::LANGUAGES[19].name),
            ("ja-jp", catalog::languages::LANGUAGES[41].name),
        ]
        .iter()
        .map(|(tag, name)| (tag.to_string(), *name))
        .collect();
        let components: Vec<(String, bool, crate::LocalizedText)> = vec![
            ("Word".to_string(), true, crate::LocalizedText::same("Word")),
            (
                "Lync".to_string(),
                false,
                crate::LocalizedText::same("Skype for Business"),
            ),
        ];
        let unsupported: Vec<String> = ["en-gb", "fr-ca", "es-mx"]
            .iter()
            .map(|tag| tag.to_string())
            .collect();
        let products = vec![ProductInput {
            id: "ProPlus2024Volume",
            gvlk: Some("XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB"),
            default_selected: true,
            names: crate::LocalizedText::new(
                "Office LTSC 专业增强版 2024",
                "Office LTSC Professional Plus 2024",
                "Office LTSC プロフェッショナル プラス 2024",
            ),
            components: &components,
            unsupported_languages: &unsupported,
        }];
        let input = ManifestInput {
            tool: "OfficeIsoBuilder",
            tool_version: "1.0.0",
            built_at: "2026-12-10T20:30:00+08:00",
            ltsc_year: 2024,
            channel: "PerpetualVL2024",
            build: "16.0.17932.21140",
            source: ".",
            odt_version: "16.0.20527.20150",
            architectures: &archs,
            languages: &languages,
            products: &products,
        };
        generate(&input)
    }

    #[test]
    fn round_trip_preserves_data() {
        let xml = sample_xml();
        let manifest = parse(&xml).expect("generated manifest must parse");
        assert_eq!(manifest.schema, SCHEMA_VERSION);
        assert_eq!(manifest.built_by.tool, "OfficeIsoBuilder");
        assert_eq!(manifest.built_by.version, "1.0.0");
        assert_eq!(manifest.built_by.at, "2026-12-10T20:30:00+08:00");

        let office = &manifest.office;
        assert_eq!(office.ltsc_year, 2024);
        assert_eq!(office.channel, "PerpetualVL2024");
        assert_eq!(office.build, "16.0.17932.21140");
        assert_eq!(office.source, ".");
        assert_eq!(office.odt_version, "16.0.20527.20150");
        assert_eq!(
            office.architectures,
            vec![Architecture::X64, Architecture::X86]
        );
        assert_eq!(
            office
                .languages
                .iter()
                .map(|l| l.tag.as_str())
                .collect::<Vec<_>>(),
            ["zh-cn", "en-us", "ja-jp"]
        );

        let product = &office.products[0];
        assert_eq!(product.id, "ProPlus2024Volume");
        assert_eq!(
            product.gvlk.as_deref(),
            Some("XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB")
        );
        assert!(product.default_selected);
        assert_eq!(
            product.names.get(UiLanguage::Zh),
            "Office LTSC 专业增强版 2024"
        );
        assert_eq!(
            product.names.get(UiLanguage::Ja),
            "Office LTSC プロフェッショナル プラス 2024"
        );
        assert_eq!(product.unsupported_languages, ["en-gb", "fr-ca", "es-mx"]);
        assert_eq!(product.components.len(), 2);
        assert_eq!(product.components[0].id, "Word");
        assert!(product.components[0].default_installed);
        assert_eq!(product.components[1].id, "Lync");
        assert!(!product.components[1].default_installed);
    }

    #[test]
    fn generated_xml_matches_design_shape() {
        let xml = sample_xml();
        assert!(xml.contains("<OfficeIsoManifest schema=\"1\">"));
        assert!(xml.contains("ltsc=\"2024\""));
        assert!(xml.contains("channel=\"PerpetualVL2024\""));
        assert!(xml.contains("<Arch id=\"x64\"/>"));
        assert!(xml.contains("gvlk=\"XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB\""));
        assert!(xml.contains("<UnsupportedLanguages>"));
        assert!(xml.contains("Office LTSC 专业增强版 2024"));
    }

    #[test]
    fn missing_name_entries_fall_back_to_english() {
        // Remove the Japanese product name; ja then resolves to English.
        let xml = sample_xml().replace(
            "<Name lang=\"ja\">Office LTSC プロフェッショナル プラス 2024</Name>\n    ",
            "",
        );
        let manifest = parse(&xml).expect("parses");
        let names = &manifest.office.products[0].names;
        assert_eq!(
            names.get(UiLanguage::Ja),
            "Office LTSC Professional Plus 2024"
        );
        assert_eq!(names.get(UiLanguage::Zh), "Office LTSC 专业增强版 2024");
    }

    #[test]
    fn missing_root_schema_attribute_is_rejected() {
        let xml = r#"<OfficeIsoManifest></OfficeIsoManifest>"#;
        assert!(matches!(
            parse(xml),
            Err(ManifestError::MissingAttribute {
                attribute: "schema",
                ..
            })
        ));
    }

    #[test]
    fn newer_schema_is_rejected_with_clear_error() {
        let xml = sample_xml().replace("schema=\"1\"", "schema=\"2\"");
        assert!(matches!(
            parse(&xml),
            Err(ManifestError::UnsupportedSchema { found: 2, known: 1 })
        ));
    }

    #[test]
    fn unknown_elements_inside_same_schema_are_tolerated() {
        let xml = sample_xml().replace(
            "<Architectures>",
            "<FutureExtension what=\"1\" /><Architectures>",
        );
        let manifest = parse(&xml).expect("unknown elements must be ignored");
        assert_eq!(manifest.office.architectures.len(), 2);
    }

    fn strip_section(xml: &str, section: &str) -> String {
        let open = format!("<{section}>");
        let close = format!("</{section}>");
        let cut = xml.find(&open).expect("section present");
        let end = xml.find(&close).expect("section close present") + close.len();
        format!("{}{}", &xml[..cut], &xml[end..])
    }

    #[test]
    fn missing_architectures_is_rejected() {
        let xml = strip_section(&sample_xml(), "Architectures");
        assert!(matches!(
            parse(&xml),
            Err(ManifestError::MissingElement {
                element: "Architectures",
                ..
            })
        ));
    }

    #[test]
    fn missing_languages_is_rejected() {
        let xml = strip_section(&sample_xml(), "Languages");
        assert!(matches!(
            parse(&xml),
            Err(ManifestError::MissingElement {
                element: "Languages",
                ..
            })
        ));
    }

    #[test]
    fn missing_products_is_rejected() {
        let xml = strip_section(&sample_xml(), "Products");
        assert!(matches!(
            parse(&xml),
            Err(ManifestError::MissingElement {
                element: "Products",
                ..
            })
        ));
    }

    #[test]
    fn invalid_arch_value_is_rejected() {
        let xml = sample_xml().replace("<Arch id=\"x64\"/>", "<Arch id=\"arm64\"/>");
        assert!(
            matches!(parse(&xml), Err(ManifestError::InvalidValue { attribute, value, .. })
                if attribute == "id" && value == "arm64")
        );
    }

    #[test]
    fn invalid_name_lang_is_rejected() {
        let xml = sample_xml().replace("<Name lang=\"ja\">", "<Name lang=\"de\">");
        assert!(
            matches!(parse(&xml), Err(ManifestError::InvalidValue { element, .. }) if element == "Name")
        );
    }

    #[test]
    fn component_default_defaults_to_true_and_product_to_false() {
        let xml = sample_xml()
            .replace(" default=\"false\"", "") // component Lync loses its explicit default
            .replace(" default=\"true\"", ""); // product ProPlus loses its explicit default
        let manifest = parse(&xml).expect("parses");
        let product = &manifest.office.products[0];
        assert!(!product.default_selected, "product default is false");
        assert!(
            product.components[1].default_installed,
            "component default is true"
        );
    }

    #[test]
    fn truncated_xml_reports_position() {
        let xml = sample_xml();
        let truncated = &xml[..xml.len() / 2];
        assert!(matches!(parse(truncated), Err(ManifestError::Xml(_, _))));
    }

    #[test]
    fn entities_in_names_survive_round_trip() {
        let xml = sample_xml().replace(
            "<Name lang=\"en\">Office LTSC Professional Plus 2024</Name>",
            "<Name lang=\"en\">Suite &quot;Pro&quot; &amp; more &lt;2024&gt;</Name>",
        );
        let manifest = parse(&xml).expect("escaped entities must parse");
        assert_eq!(
            manifest.office.products[0].names.get(UiLanguage::En),
            "Suite \"Pro\" & more <2024>"
        );
    }
}
