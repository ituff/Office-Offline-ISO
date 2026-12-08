//! The installer wizard (DESIGN 9.3): welcome → products → components →
//! languages → architecture/options → confirm → installing → result.
//! Defaults follow DESIGN 9.4; forward navigation gates on validate.rs
//! rules V1-V9 (DESIGN 9.5). Install execution lives in install.rs (2.5/2.6).

use crate::detect::Environment;
use officeiso_core::manifest::{Architecture, IsoManifest};
use officeiso_core::validate::{self, ActivationInput, SelectionContext};
use officeiso_core::{UiLanguage, catalog};
use officeiso_winui::{Chrome, ControlId, Kind, Place, Rect, Role, Window};

const W: i32 = 880;
const H: i32 = 660;
const TOP: i32 = 156;
const SIDE: i32 = 24;
const INNER: i32 = W - 2 * SIDE;
const CARD_H: i32 = 404;
const FOOTER_Y: i32 = H - 76 + 21;
const BUTTON_H: i32 = 34;

/// Wizard pages in order; Back/Next move through them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Welcome,
    Products,
    Components,
    Languages,
    Architecture,
    Confirm,
    Installing,
    Result,
}

/// Control id blocks: page content uses 100.., nav buttons 10...
const ID_NEXT: ControlId = ControlId(10);
const ID_BACK: ControlId = ControlId(11);
const ID_ABOUT: ControlId = ControlId(12);

/// Screenshot/QA aid: open straight on a page (`OFFICEISO_START_PAGE`).
///
/// The wizard is a strict forward flow, so reviewing a single page otherwise
/// means clicking through every earlier step. Only the page cursor moves; no
/// selection or install state is touched.
fn start_page() -> Page {
    match std::env::var("OFFICEISO_START_PAGE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "products" => Page::Products,
        "components" => Page::Components,
        "languages" => Page::Languages,
        "architecture" => Page::Architecture,
        "confirm" => Page::Confirm,
        "result" => Page::Result,
        _ => Page::Welcome,
    }
}

/// The whole wizard state.
pub struct Wizard {
    manifest: IsoManifest,
    environment: Environment,
    language: UiLanguage,
    page: Page,
    // selections (DESIGN 9.4 defaults applied at construction)
    selected_products: Vec<String>,
    included_components: Vec<(String, Vec<String>)>,
    primary_language: String,
    additional_languages: Vec<String>,
    architecture: Architecture,
    remove_msi: bool,
    force_app_shutdown: bool,
    activation: ActivationInput,
    use_activation: bool,
    license_accepted: bool,
    /// `(success, setup exit code)` once the install finished (9.7).
    install_outcome: Option<(bool, u32)>,
    /// Activation section state (9.8).
    activation_output: String,
    activation_running: bool,
}

/// Opens the main window and runs the message loop (blocking).
pub fn open(manifest: IsoManifest, environment: Environment, language: UiLanguage) {
    // DESIGN 9.4 defaults.
    let default_products: Vec<String> = manifest
        .office
        .products
        .iter()
        .filter(|p| p.default_selected)
        .map(|p| p.id.clone())
        .collect();
    let included_components: Vec<(String, Vec<String>)> = manifest
        .office
        .products
        .iter()
        .filter(|p| p.default_selected && !p.components.is_empty())
        .map(|p| {
            (
                p.id.clone(),
                p.components
                    .iter()
                    .filter(|c| c.default_installed)
                    .map(|c| c.id.clone())
                    .collect(),
            )
        })
        .collect();
    let primary_language = system_language_tag()
        .and_then(|tag| {
            manifest
                .office
                .languages
                .iter()
                .find(|l| l.tag.eq_ignore_ascii_case(&tag))
        })
        .map(|l| l.tag.clone())
        .or_else(|| manifest.office.languages.first().map(|l| l.tag.clone()))
        .unwrap_or_else(|| "en-us".to_string());
    let architecture = environment
        .installed
        .as_ref()
        .and_then(|office| office.architecture())
        .or(match environment.os_architecture {
            officeiso_winui::sysinfo::OsArchitecture::X86 => Some(Architecture::X86),
            _ => Some(Architecture::X64), // X64 and ARM64 default to x64 (V5)
        })
        .unwrap_or(Architecture::X64);

    let page = start_page();
    let wizard = Box::leak(Box::new(Wizard {
        manifest,
        environment,
        language,
        page,
        selected_products: default_products,
        included_components,
        primary_language,
        additional_languages: Vec::new(),
        architecture,
        remove_msi: false,
        force_app_shutdown: false,
        // The disc ships a GVLK for every product, so "use the built-in key"
        // is the path that needs no typing; the manual key stays one click
        // away and its field is disabled until it is picked.
        activation: ActivationInput {
            use_product_gvlk: true,
            ..ActivationInput::default()
        },
        use_activation: false,
        license_accepted: false,
        // The result page has nothing to show before a run; give the QA path a
        // representative outcome so the layout can be reviewed.
        install_outcome: (page == Page::Result).then_some((true, 0)),
        activation_output: if page == Page::Result {
            // Multi-line edits need CRLF, not LF.
            "Microsoft (R) Windows Script Host 5.812\r\n\
             ---Processing--------------------------\r\n\
             LICENSE NAME: Office LTSC Professional Plus 2024\r\n\
             LICENSE DESCRIPTION: Office LTSC Professional Plus 2024\r\n\
             LICENSE STATUS:  ---LICENSED---\r\n\
             ---Exiting-----------------------------\r\n"
                .to_string()
        } else {
            String::new()
        },
        activation_running: false,
    }));

    let title = wizard.title().to_string();
    let mut window = Window::new(&title, W, H, language).expect("wizard window");
    bind_wizard(wizard);
    window.set_on_command(Box::new(|window, id, code| {
        wizard_on_command(window, id, code)
    }));
    window.set_on_task(Box::new(|window, _id, event| {
        handle_task(window, wizard_slot(), _id, event)
    }));
    let wizard = wizard_slot();
    wizard_render(&mut window, wizard);
    window.show();
    officeiso_winui::run_message_loop();
}

fn wizard_title(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::Zh => "Office 安装向导",
        UiLanguage::En => "Office Setup Wizard",
        UiLanguage::Ja => "Office セットアップ ウィザード",
        other => officeiso_core::i18n::translate(other, "Office Setup Wizard")
            .unwrap_or("Office Setup Wizard"),
    }
}

impl Wizard {
    fn title(&self) -> &str {
        wizard_title(self.language)
    }

    fn page_subtitle(&self, page: Page) -> String {
        let (zh, en, ja): (&str, &str, &str) = match page {
            Page::Welcome => (
                "本光盘可离线安装，安装过程不需要网络。",
                "This disc installs offline; no network is needed.",
                "このディスクはオフラインでインストールできます。",
            ),
            Page::Products => (
                "选择要安装的产品；Visio 与 Project 没有可选组件。",
                "Pick the products to install; Visio and Project have no components.",
                "インストールする製品を選択します。Visio と Project にコンポーネントはありません。",
            ),
            Page::Components => (
                "取消勾选即可不安装对应组件。",
                "Clear a checkbox to skip that component.",
                "チェックを外すとそのコンポーネントをインストールしません。",
            ),
            Page::Languages => (
                "主语言决定 Office 界面语言，安装后不能更改。",
                "The primary language sets the Office UI language and cannot change later.",
                "主言語が Office の UI 言語になり、後から変更できません。",
            ),
            Page::Architecture => (
                "位数必须与已安装的 Office 一致。",
                "The bitness must match any installed Office.",
                "ビット数は既存の Office と一致する必要があります。",
            ),
            Page::Confirm => (
                "核对摘要；激活设置可以留空，安装后再填。",
                "Review the summary; activation can be left empty and set later.",
                "内容を確認します。ライセンス認証は後から設定できます。",
            ),
            Page::Installing => (
                "Office 安装程序正在运行，请勿关闭窗口。",
                "The Office setup program is running; keep this window open.",
                "Office セットアップの実行中です。ウィンドウを閉じないでください。",
            ),
            Page::Result => (
                "安装结束后可在此查看许可证状态。",
                "Check the license status here after the install.",
                "インストール後にライセンス状態を確認できます。",
            ),
        };
        loc(self.language, zh, en, ja)
    }

    /// The catalog display text of a manifest product, localized.
    fn product_label(&self, product_id: &str) -> String {
        self.manifest
            .office
            .products
            .iter()
            .find(|p| p.id == product_id)
            .map(|p| p.names.get(self.language).to_string())
            .unwrap_or_else(|| product_id.to_string())
    }

    fn language_name(&self, tag: &str) -> String {
        catalog::languages::LANGUAGES
            .iter()
            .find(|l| l.tag == tag)
            .map(|l| l.name.get(self.language).to_string())
            .unwrap_or_else(|| tag.to_string())
    }
}

/// Localized fixed strings helper (zh, en, ja inline; the rest via `i18n`).
fn loc(language: UiLanguage, zh: &str, en: &str, ja: &str) -> String {
    officeiso_core::i18n::text(language, zh, en, ja)
}

fn card(window: &mut Window, x: i32, y: i32, w: i32, h: i32) {
    // Keep the card clear of the footer when the client area came out shorter
    // than the design height (a 768-line screen, a remote session).
    let h = h.min(window.client_height() - 24 - y).max(120);
    window.add_card(Rect { x, y, w, h });
}

/// Footer row top, derived from the real client height: the design value at the
/// nominal 660, higher when the window had to be clamped to a short screen.
fn footer_y(window: &Window) -> i32 {
    (window.client_height() - 55).min(FOOTER_Y)
}

fn heading(window: &mut Window, id: u16, text: &str, x: i32, y: i32) {
    window
        .add_label(
            ControlId(id),
            text,
            Role::Heading,
            Place::At(Rect {
                x,
                y,
                w: 500,
                h: 24,
            }),
        )
        .expect("heading");
}

// Eight arguments is the whole point of a layout helper: callers would
// otherwise repeat `Place::At(Rect { .. })` for every caption.
#[allow(clippy::too_many_arguments)]
fn label(window: &mut Window, id: u16, text: &str, role: Role, x: i32, y: i32, w: i32, h: i32) {
    window
        .add_label(ControlId(id), text, role, Place::At(Rect { x, y, w, h }))
        .expect("label");
}

/// Rebuilds the page content inside the window for the current wizard page.
fn wizard_render(window: &mut Window, wizard: &Wizard) {
    window.reset_page();
    let steps = vec![
        loc(wizard.language, "产品", "Products", "製品"),
        loc(wizard.language, "组件", "Components", "コンポーネント"),
        loc(wizard.language, "语言", "Languages", "言語"),
        loc(wizard.language, "架构", "Architecture", "アーキテクチャ"),
        loc(wizard.language, "确认", "Confirm", "確認"),
    ];
    let active = match wizard.page {
        Page::Products => Some(0),
        Page::Components => Some(1),
        Page::Languages => Some(2),
        Page::Architecture => Some(3),
        Page::Confirm | Page::Installing => Some(4),
        _ => None,
    };
    window.set_chrome(Chrome {
        title: wizard.title().to_string(),
        subtitle: wizard.page_subtitle(wizard.page),
        steps,
        active,
    });
    match wizard.page {
        Page::Welcome => render_welcome(window, wizard),
        Page::Products => render_products(window, wizard),
        Page::Components => render_components(window, wizard),
        Page::Languages => render_languages(window, wizard),
        Page::Architecture => render_architecture(window, wizard),
        Page::Confirm => render_confirm(window, wizard),
        Page::Installing => render_installing(window, wizard),
        Page::Result => render_result(window, wizard),
    }
    if wizard.page != Page::Installing {
        render_nav(window, wizard);
    }
    window.relayout();
}

fn render_nav(window: &mut Window, wizard: &Wizard) {
    let footer = footer_y(window);
    let back_label = loc(wizard.language, "上一步", "Back", "戻る");
    window
        .add_fixed(
            ID_BACK,
            Kind::Button,
            &back_label,
            Place::At(Rect {
                x: SIDE,
                y: footer,
                w: 96,
                h: BUTTON_H,
            }),
        )
        .expect("back");
    window.set_enabled(ID_BACK, wizard.page != Page::Welcome);
    let about_label = loc(wizard.language, "关于", "About", "バージョン情報");
    window
        .add_fixed(
            ID_ABOUT,
            Kind::Button,
            &about_label,
            Place::At(Rect {
                x: SIDE + 106,
                y: footer,
                w: 96,
                h: BUTTON_H,
            }),
        )
        .expect("about");

    if wizard.page == Page::Confirm {
        // The confirm page owns its Install button (rendered there).
        return;
    }
    let (next_label, width) = match wizard.page {
        Page::Result => (loc(wizard.language, "关闭", "Close", "閉じる"), 96),
        _ => (loc(wizard.language, "下一步", "Next", "次へ"), 120),
    };
    window
        .add_fixed(
            ID_NEXT,
            Kind::Button,
            &next_label,
            Place::At(Rect {
                x: W - SIDE - width,
                y: footer,
                w: width,
                h: BUTTON_H,
            }),
        )
        .expect("next");
    window.set_primary(ID_NEXT, true);
}

fn render_welcome(window: &mut Window, wizard: &Wizard) {
    card(window, SIDE, TOP, INNER, CARD_H);
    heading(
        window,
        101,
        &loc(
            wizard.language,
            "环境检测",
            "Environment check",
            "環境チェック",
        ),
        SIDE + 22,
        TOP + 20,
    );
    let environment = &wizard.environment;
    let os = format!(
        "{:?}{}",
        environment.os_architecture,
        if environment.is_wow64 {
            loc(wizard.language, "（兼容模式）", " (WOW64)", "（WOW64）")
        } else {
            String::new()
        }
    );
    let installed = environment
        .installed
        .as_ref()
        .map(|office| {
            format!(
                "{}  ·  {}  ·  {}",
                office.product_ids.join(", "),
                office.version,
                office.platform
            )
        })
        .unwrap_or_else(|| {
            loc(
                wizard.language,
                "未检测到已安装的 Office",
                "no Office detected",
                "Office は検出されませんでした",
            )
        });
    let running = if environment.running_office_processes.is_empty() {
        loc(
            wizard.language,
            "没有正在运行的 Office 程序",
            "no Office apps running",
            "実行中の Office アプリはありません",
        )
    } else {
        environment.running_office_processes.join(", ")
    };
    let free = officeiso_winui::sysinfo::disk_free_bytes("C:\\");
    let rows = [
        (loc(wizard.language, "系统", "System", "システム"), os),
        (
            loc(
                wizard.language,
                "已装 Office",
                "Installed Office",
                "既存の Office",
            ),
            installed,
        ),
        (
            loc(wizard.language, "正在运行", "Running", "実行中"),
            running,
        ),
        (
            loc(
                wizard.language,
                "系统盘剩余",
                "Free on system drive",
                "システム ドライブの空き",
            ),
            format!("{:.1} GB", free as f64 / 1e9),
        ),
        (
            loc(
                wizard.language,
                "光盘内容",
                "Disc contents",
                "ディスクの内容",
            ),
            format!(
                "LTSC {}  ·  {}  ·  {}",
                wizard.manifest.office.ltsc_year,
                wizard.manifest.office.build,
                wizard.manifest.office.channel
            ),
        ),
    ];
    for (index, (key, value)) in rows.iter().enumerate() {
        let y = TOP + 60 + index as i32 * 44;
        label(
            window,
            110 + index as u16,
            key,
            Role::Muted,
            SIDE + 24,
            y,
            160,
            22,
        );
        label(
            window,
            120 + index as u16,
            value,
            Role::Body,
            SIDE + 200,
            y,
            600,
            22,
        );
    }
    if environment.msi_office {
        label(
            window,
            105,
            &loc(
                wizard.language,
                "检测到旧版 MSI 方式安装的 Office，建议在下一步勾选“移除旧版”。",
                "An older MSI-installed Office was found; enable “Remove earlier MSI Office” next.",
                "旧 MSI 版 Office を検出しました。次の画面で削除を選択してください。",
            ),
            Role::Danger,
            SIDE + 24,
            TOP + 268,
            780,
            24,
        );
    }
    label(
        window,
        104,
        &loc(
            wizard.language,
            "本光盘内的 Office 安装文件与 ODT 均为微软原版；安装过程不联网。\r\n激活只调用 Office 自带的 ospp.vbs，不包含任何破解手段。",
            "The payload and ODT on this disc are Microsoft originals; the install does not use the network.\r\nActivation only calls the Office-provided ospp.vbs; no cracking is included.",
            "ディスク内の Office と ODT は Microsoft の原本です。インストール時にネットワークは使いません。\r\nライセンス認証は Office 付属の ospp.vbs のみを使用します。",
        ),
        Role::Muted,
        SIDE + 24,
        TOP + 344,
        780,
        80,
    );
}

fn render_products(window: &mut Window, wizard: &Wizard) {
    card(window, SIDE, TOP, INNER, CARD_H);
    heading(
        window,
        101,
        &loc(wizard.language, "产品", "Products", "製品"),
        SIDE + 22,
        TOP + 20,
    );
    for (index, product) in wizard.manifest.office.products.iter().enumerate() {
        let y = TOP + 64 + index as i32 * 48;
        let id = ControlId(120 + index as u16);
        window
            .add_fixed(
                id,
                Kind::CheckBox,
                product.names.get(wizard.language),
                Place::At(Rect {
                    x: SIDE + 24,
                    y,
                    w: 520,
                    h: 26,
                }),
            )
            .expect("product checkbox");
        window.set_checked(id, wizard.selected_products.contains(&product.id));
        let note = if product.components.is_empty() {
            loc(
                wizard.language,
                "没有可选组件",
                "no optional components",
                "オプションのコンポーネントなし",
            )
        } else {
            format!(
                "{} {}",
                product.components.len(),
                loc(
                    wizard.language,
                    "个组件可选",
                    "components",
                    "コンポーネント"
                )
            )
        };
        label(
            window,
            140 + index as u16,
            &note,
            Role::Small,
            SIDE + 560,
            y + 4,
            240,
            20,
        );
    }
    label(
        window,
        104,
        &loc(
            wizard.language,
            "一次安装会同时处理全部所选产品。产品勾选不改变安装文件的大小。",
            "One run installs every selected product. The selection does not change the payload size.",
            "1 回の実行で選択したすべての製品をインストールします。選択はペイロードのサイズを変えません。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 350,
        780,
        40,
    );
}

fn render_components(window: &mut Window, wizard: &Wizard) {
    let mut y = TOP + 20;
    let mut running = 0u16;
    for product in &wizard.manifest.office.products {
        if !wizard.selected_products.contains(&product.id) || product.components.is_empty() {
            continue;
        }
        heading(
            window,
            102 + running,
            product.names.get(wizard.language),
            SIDE + 22,
            y,
        );
        y += 34;
        let included = wizard
            .included_components
            .iter()
            .find(|(id, _)| id == &product.id)
            .map(|(_, components)| components.clone())
            .unwrap_or_default();
        for (index, component) in product.components.iter().enumerate() {
            let column = index % 2;
            let row = index / 2;
            let id = ControlId(130 + running + index as u16);
            window
                .add_fixed(
                    id,
                    Kind::CheckBox,
                    component.names.get(wizard.language),
                    Place::At(Rect {
                        x: SIDE + 24 + column as i32 * 380,
                        y: y + row as i32 * 34,
                        w: 340,
                        h: 24,
                    }),
                )
                .expect("component checkbox");
            window.set_checked(id, included.contains(&component.id));
        }
        let rows = product.components.len().div_ceil(2) as i32;
        y += rows * 34 + 24;
        running += product.components.len() as u16;
    }
    label(
        window,
        104,
        &loc(
            wizard.language,
            "取消勾选的组件不会安装；安装后仍可通过控制面板修改。",
            "Unchecked components are skipped; you can change them later in Control Panel.",
            "チェックを外したコンポーネントはインストールされません。後からコントロール パネルで変更できます。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 352,
        780,
        40,
    );
    card(window, SIDE, TOP, INNER, CARD_H);
}

fn render_languages(window: &mut Window, wizard: &Wizard) {
    card(window, SIDE, TOP, INNER, CARD_H);
    heading(
        window,
        101,
        &loc(wizard.language, "语言", "Languages", "言語"),
        SIDE + 22,
        TOP + 20,
    );
    label(
        window,
        102,
        &loc(
            wizard.language,
            "主语言（决定 Office 界面语言）",
            "Primary language (sets the Office UI language)",
            "主言語（Office の UI 言語）",
        ),
        Role::Muted,
        SIDE + 24,
        TOP + 58,
        400,
        20,
    );
    let tags: Vec<String> = wizard
        .manifest
        .office
        .languages
        .iter()
        .map(|l| l.tag.clone())
        .collect();
    let display: Vec<String> = wizard
        .manifest
        .office
        .languages
        .iter()
        .map(|l| format!("{}  ·  {}", wizard.language_name(&l.tag), l.tag))
        .collect();
    window
        .add_fixed(
            ControlId(150),
            Kind::ComboBox,
            "",
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 82,
                w: 420,
                h: 260,
            }),
        )
        .expect("primary combo");
    let selected = tags
        .iter()
        .position(|tag| tag == &wizard.primary_language)
        .unwrap_or(0);
    window.control(ControlId(150)).set_items(&display, selected);
    label(
        window,
        103,
        &loc(
            wizard.language,
            "附加语言（作为语言包安装，可多选）",
            "Additional languages (installed as language packs)",
            "追加言語（言語パックとしてインストール）",
        ),
        Role::Muted,
        SIDE + 24,
        TOP + 130,
        600,
        20,
    );
    window
        .add_fixed(
            ControlId(151),
            Kind::CheckList,
            "",
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 154,
                w: 780,
                h: 200,
            }),
        )
        .expect("additional languages");
    let items: Vec<String> = wizard
        .manifest
        .office
        .languages
        .iter()
        .filter(|l| l.tag != wizard.primary_language)
        .map(|l| format!("{}   ·   {}", wizard.language_name(&l.tag), l.tag))
        .collect();
    let list = window.control(ControlId(151));
    list.set_list_items(&items);
    let mut index = 0usize;
    for language in &wizard.manifest.office.languages {
        if language.tag == wizard.primary_language {
            continue;
        }
        list.set_list_checked(index, wizard.additional_languages.contains(&language.tag));
        index += 1;
    }
}

fn render_architecture(window: &mut Window, wizard: &Wizard) {
    card(window, SIDE, TOP, INNER, CARD_H);
    heading(
        window,
        101,
        &loc(wizard.language, "架构", "Architecture", "アーキテクチャ"),
        SIDE + 22,
        TOP + 20,
    );
    let forced = validate_forced_architecture(wizard);
    let labels = [
        (
            Architecture::X64,
            loc(wizard.language, "64 位", "64-bit", "64 ビット"),
        ),
        (
            Architecture::X86,
            loc(wizard.language, "32 位", "32-bit", "32 ビット"),
        ),
    ];
    for (index, (arch, label)) in labels.iter().enumerate() {
        let available = wizard.manifest.office.architectures.contains(arch);
        let locked = forced == Some(*arch);
        let text = if available {
            match forced {
                Some(forced_arch) if forced_arch == *arch => format!(
                    "{label}  ·  {}",
                    loc(wizard.language, "已锁定", "locked", "固定")
                ),
                _ => label.clone(),
            }
        } else {
            format!(
                "{label}  ·  {}",
                loc(
                    wizard.language,
                    "本光盘不含",
                    "not on this disc",
                    "このディスクにない"
                )
            )
        };
        let id = ControlId(160 + index as u16);
        window
            .add_fixed(
                id,
                Kind::RadioButton,
                &text,
                Place::At(Rect {
                    x: SIDE + 24,
                    y: TOP + 58 + index as i32 * 38,
                    w: 420,
                    h: 24,
                }),
            )
            .expect("arch radio");
        window.set_enabled(id, available && (forced.is_none() || locked));
    }
    // One click moves the selection; `BM_SETCHECK` would tick both.
    window.select_radio(ControlId(if wizard.architecture == Architecture::X64 {
        160
    } else {
        161
    }));
    label(
        window,
        102,
        &loc(
            wizard.language,
            "同一台电脑上的 Office 产品必须位数一致；已装 Office 时这里会自动锁定。",
            "All Office products on a machine must share one bitness; it locks automatically when Office is installed.",
            "同じ PC の Office はビット数を揃える必要があります。既存の Office がある場合は自動で固定されます。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 140,
        780,
        40,
    );

    heading(
        window,
        103,
        &loc(wizard.language, "可选项", "Options", "オプション"),
        SIDE + 22,
        TOP + 200,
    );
    let options = [
        (
            ControlId(162),
            wizard.remove_msi,
            loc(
                wizard.language,
                "移除旧版 MSI 方式安装的 Office",
                "Remove earlier MSI-installed Office",
                "旧 MSI 版 Office を削除する",
            ),
        ),
        (
            ControlId(163),
            wizard.force_app_shutdown,
            loc(
                wizard.language,
                "安装前关闭正在运行的 Office 程序",
                "Close running Office apps before installing",
                "実行中の Office を終了してからインストールする",
            ),
        ),
    ];
    for (index, (id, checked, label)) in options.into_iter().enumerate() {
        window
            .add_fixed(
                id,
                Kind::CheckBox,
                &label,
                Place::At(Rect {
                    x: SIDE + 24,
                    y: TOP + 238 + index as i32 * 38,
                    w: 700,
                    h: 24,
                }),
            )
            .expect("option");
        window.set_checked(id, checked);
    }
    label(
        window,
        104,
        &loc(
            wizard.language,
            "安装程序按此架构生成 configuration.xml，并调用对应架构的 setup.exe 执行安装。",
            "Setup writes this architecture into configuration.xml and runs the matching setup.exe.",
            "このアーキテクチャで configuration.xml を生成し、対応する setup.exe を実行します。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 352,
        780,
        40,
    );
}

fn validate_forced_architecture(wizard: &Wizard) -> Option<Architecture> {
    if let Some(office) = &wizard.environment.installed {
        return office.architecture();
    }
    match wizard.environment.os_architecture {
        officeiso_winui::sysinfo::OsArchitecture::Arm64 => Some(Architecture::X64),
        _ if wizard.manifest.office.architectures.len() == 1 => {
            Some(wizard.manifest.office.architectures[0])
        }
        _ => None,
    }
}

fn render_confirm(window: &mut Window, wizard: &Wizard) {
    let footer = footer_y(window);
    card(window, SIDE, TOP, 500, CARD_H);
    heading(
        window,
        101,
        &loc(wizard.language, "摘要", "Summary", "概要"),
        SIDE + 22,
        TOP + 20,
    );
    let products: Vec<String> = wizard
        .selected_products
        .iter()
        .map(|id| wizard.product_label(id))
        .collect();
    let rows = [
        (
            loc(wizard.language, "产品", "Products", "製品"),
            products.join(" / "),
        ),
        (
            loc(wizard.language, "主语言", "Primary language", "主言語"),
            format!(
                "{} ({})",
                wizard.language_name(&wizard.primary_language),
                wizard.primary_language
            ),
        ),
        (
            loc(wizard.language, "附加语言", "Additional", "追加"),
            if wizard.additional_languages.is_empty() {
                "-".to_string()
            } else {
                wizard
                    .additional_languages
                    .iter()
                    .map(|tag| wizard.language_name(tag))
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        ),
        (
            loc(wizard.language, "架构", "Architecture", "アーキテクチャ"),
            wizard.architecture.id().to_string(),
        ),
        (
            loc(wizard.language, "选项", "Options", "オプション"),
            match (wizard.remove_msi, wizard.force_app_shutdown) {
                (false, false) => "-".to_string(),
                (true, false) => "RemoveMSI".to_string(),
                (false, true) => "FORCEAPPSHUTDOWN".to_string(),
                (true, true) => "RemoveMSI + FORCEAPPSHUTDOWN".to_string(),
            },
        ),
    ];
    for (index, (key, value)) in rows.iter().enumerate() {
        let y = TOP + 60 + index as i32 * 42;
        label(
            window,
            110 + index as u16,
            key,
            Role::Muted,
            SIDE + 24,
            y,
            100,
            20,
        );
        label(
            window,
            120 + index as u16,
            value,
            Role::Body,
            SIDE + 130,
            y,
            340,
            22,
        );
    }
    let consent = loc(
        wizard.language,
        "我已阅读并同意许可声明",
        "I have read and accept the license terms",
        "ライセンス条項を読み、同意します",
    );
    window
        .add_fixed(
            ControlId(170),
            Kind::CheckBox,
            &consent,
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 296,
                w: 450,
                h: 24,
            }),
        )
        .expect("consent");
    window.set_checked(ControlId(170), wizard.license_accepted);
    label(
        window,
        104,
        &loc(
            wizard.language,
            "安装将调用光盘内的 setup.exe，全程离线。",
            "The install calls setup.exe from this disc; it stays offline.",
            "インストールはディスク内の setup.exe を使用し、オフラインで実行されます。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 336,
        440,
        40,
    );

    card(window, SIDE + 516, TOP, INNER - 516, CARD_H);
    heading(
        window,
        102,
        &loc(
            wizard.language,
            "激活设置（可选）",
            "Activation (optional)",
            "ライセンス認証（任意）",
        ),
        SIDE + 538,
        TOP + 20,
    );
    label(
        window,
        103,
        &loc(wizard.language, "KMS 服务器", "KMS host", "KMS ホスト"),
        Role::Muted,
        SIDE + 538,
        TOP + 58,
        260,
        20,
    );
    window
        .add_fixed(
            ControlId(171),
            Kind::SingleLine,
            &wizard.activation.kms_host,
            Place::At(Rect {
                x: SIDE + 538,
                y: TOP + 82,
                w: 268,
                h: 30,
            }),
        )
        .expect("host");
    window
        .control(ControlId(171))
        .set_cue_banner("kms.example.com");
    label(
        window,
        105,
        &loc(
            wizard.language,
            "端口（默认 1688）",
            "Port (default 1688)",
            "ポート（既定 1688）",
        ),
        Role::Muted,
        SIDE + 538,
        TOP + 122,
        260,
        20,
    );
    window
        .add_fixed(
            ControlId(172),
            Kind::SingleLine,
            &wizard.activation.kms_port_text,
            Place::At(Rect {
                x: SIDE + 538,
                y: TOP + 146,
                w: 120,
                h: 30,
            }),
        )
        .expect("port");
    window.control(ControlId(172)).set_cue_banner("1688");
    // A checkbox, not a radio pair: the native radio group fires the sibling's
    // click notification too, so the "manual key" field kept flipping back on.
    window
        .add_fixed(
            ControlId(173),
            Kind::CheckBox,
            &loc(
                wizard.language,
                "使用光盘内置 GVLK",
                "Use the catalog GVLK",
                "ディスク内蔵の GVLK",
            ),
            Place::At(Rect {
                x: SIDE + 538,
                y: TOP + 194,
                w: 268,
                h: 24,
            }),
        )
        .expect("gvlk");
    window.set_checked(ControlId(173), wizard.activation.use_product_gvlk);
    label(
        window,
        107,
        &loc(
            wizard.language,
            "手输密钥（MAK）",
            "Manual key (MAK)",
            "手動キー（MAK）",
        ),
        Role::Muted,
        SIDE + 538,
        TOP + 226,
        268,
        20,
    );
    window
        .add_fixed(
            ControlId(175),
            Kind::SingleLine,
            &wizard.activation.manual_key_text,
            Place::At(Rect {
                x: SIDE + 538,
                y: TOP + 250,
                w: 268,
                h: 30,
            }),
        )
        .expect("mak key");
    // The manual key only applies when the built-in GVLK is switched off.
    window.set_enabled(ControlId(175), !wizard.activation.use_product_gvlk);
    label(
        window,
        106,
        &loc(
            wizard.language,
            "留空则不执行激活；安装后仍可在结果页填写。",
            "Leave empty to skip activation; you can set it on the result page.",
            "空欄の場合は認証を行いません。結果画面でも設定できます。",
        ),
        Role::Small,
        SIDE + 538,
        TOP + 292,
        268,
        60,
    );

    let install = loc(
        wizard.language,
        "一键安装",
        "Install now",
        "インストール開始",
    );
    // Wide enough for the longest translation ("Installer maintenant", 20
    // characters); the shorter ones simply centre in the extra space.
    window
        .add_fixed(
            ID_NEXT,
            Kind::Button,
            &install,
            Place::At(Rect {
                x: W - SIDE - 184,
                y: footer,
                w: 184,
                h: BUTTON_H,
            }),
        )
        .expect("install");
    window.set_primary(ID_NEXT, true);
    window.set_enabled(ID_NEXT, wizard.license_accepted);
}

fn render_installing(window: &mut Window, wizard: &Wizard) {
    card(window, SIDE, TOP, INNER, CARD_H);
    heading(
        window,
        101,
        &loc(wizard.language, "正在安装", "Installing", "インストール中"),
        SIDE + 22,
        TOP + 20,
    );
    label(
        window,
        102,
        &loc(
            wizard.language,
            "Office 安装程序正在运行，请稍候。",
            "The Office setup program is running, please wait.",
            "Office セットアップを実行しています。しばらくお待ちください。",
        ),
        Role::Body,
        SIDE + 24,
        TOP + 70,
        780,
        24,
    );
    window
        .add_fixed(
            ControlId(190),
            Kind::Progress,
            "",
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 110,
                w: 780,
                h: 12,
            }),
        )
        .expect("install progress");
    window.set_progress(ControlId(190), None);
    label(
        window,
        103,
        &loc(
            wizard.language,
            "安装界面由 Office 自带，可能在本窗口之后弹出。",
            "Office's own setup UI may appear behind this window.",
            "Office のセットアップ画面がこのウィンドウの背後に表示される場合があります。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 140,
        780,
        40,
    );
}

fn render_result(window: &mut Window, wizard: &Wizard) {
    card(window, SIDE, TOP, INNER, CARD_H);
    let (success, exit_code) = wizard.install_outcome.unwrap_or((false, 0));
    let (icon, role) = if success {
        ("✓", Role::Success)
    } else {
        ("✕", Role::Danger)
    };
    label(window, 101, icon, role, SIDE + 22, TOP + 24, 32, 32);
    label(
        window,
        102,
        &if success {
            loc(
                wizard.language,
                "安装完成",
                "Installation finished",
                "インストール完了",
            )
        } else {
            loc(
                wizard.language,
                "安装失败",
                "Installation failed",
                "インストール失敗",
            )
        },
        Role::Heading,
        SIDE + 64,
        TOP + 24,
        600,
        32,
    );
    let log_path = crate::log::path();
    label(
        window,
        103,
        &format!(
            "{}: {}   ·   {}: {}",
            loc(wizard.language, "退出码", "Exit code", "終了コード"),
            exit_code,
            loc(wizard.language, "日志", "Log", "ログ"),
            log_path.display()
        ),
        Role::Small,
        SIDE + 24,
        TOP + 68,
        780,
        20,
    );
    let open_log = loc(wizard.language, "打开日志", "Open log", "ログを開く");
    window
        .add_fixed(
            ControlId(183),
            Kind::Button,
            &open_log,
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 94,
                w: 110,
                h: 32,
            }),
        )
        .expect("open log");

    label(
        window,
        104,
        &loc(wizard.language, "激活", "Activation", "ライセンス認証"),
        Role::Subheading,
        SIDE + 24,
        TOP + 148,
        200,
        22,
    );
    window
        .add_fixed(
            ControlId(180),
            Kind::ReadOnly,
            &wizard.activation_output,
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 176,
                w: 780,
                h: 140,
            }),
        )
        .expect("activation output");
    window.set_role(ControlId(180), Role::Mono);
    let status = loc(
        wizard.language,
        "查看许可证状态",
        "License status",
        "ライセンス状態",
    );
    let clear = loc(
        wizard.language,
        "清除 KMS 设置",
        "Clear KMS host",
        "KMS 設定を解除",
    );
    window
        .add_fixed(
            ControlId(181),
            Kind::Button,
            &status,
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 332,
                w: 140,
                h: 32,
            }),
        )
        .expect("status");
    window
        .add_fixed(
            ControlId(182),
            Kind::Button,
            &clear,
            Place::At(Rect {
                x: SIDE + 176,
                y: TOP + 332,
                w: 140,
                h: 32,
            }),
        )
        .expect("clear");
    let busy = wizard.activation_running;
    window.set_enabled(ControlId(181), !busy);
    window.set_enabled(ControlId(182), !busy);
}

/// Command dispatch: nav + per-page control updates.
fn wizard_on_command(window: &mut Window, id: ControlId, code: u16) {
    let wizard: &'static mut Wizard = wizard_slot();
    match id {
        ID_ABOUT => open_about(window, wizard),
        ID_BACK => {
            harvest_page(window, wizard);
            wizard.page = match wizard.page {
                Page::Products => Page::Welcome,
                Page::Components => Page::Products,
                Page::Languages => Page::Components,
                Page::Architecture => Page::Languages,
                Page::Confirm => Page::Architecture,
                other => other,
            };
            wizard_render(window, wizard);
        }
        ID_NEXT => {
            harvest_page(window, wizard);
            if wizard.page == Page::Confirm && wizard.license_accepted {
                // V1-V9 with the activation section filled in (V6/V7/V8).
                let settings = activation_settings(wizard);
                wizard.use_activation = settings.is_configured();
                let activation_ref = if wizard.use_activation {
                    Some(&wizard.activation)
                } else {
                    None
                };
                let issues = validate_with_activation(wizard, activation_ref);
                if !issues.is_empty() {
                    let text = issues
                        .iter()
                        .map(|issue| issue.message.get(wizard.language))
                        .collect::<Vec<_>>()
                        .join("\r\n");
                    officeiso_winui::show_error_dialog(wizard.title(), &text);
                    return;
                }
                start_install(window, wizard);
                return;
            }
            if wizard.page == Page::Result {
                std::process::exit(0);
            }
            let issues = validate_current(wizard);
            if issues.is_empty() {
                wizard.page = match wizard.page {
                    Page::Welcome => Page::Products,
                    Page::Products => Page::Components,
                    Page::Components => Page::Languages,
                    Page::Languages => Page::Architecture,
                    Page::Architecture => Page::Confirm,
                    other => other,
                };
            } else {
                let text = issues
                    .iter()
                    .map(|issue| issue.message.get(wizard.language))
                    .collect::<Vec<_>>()
                    .join("\r\n");
                officeiso_winui::show_error_dialog(wizard.title(), &text);
                return;
            }
            wizard_render(window, wizard);
        }
        ControlId(150) if code == 1 => {
            // Primary language changed: rebuild the additional-language list.
            if let Some(language) = window
                .control(ControlId(150))
                .selected_index()
                .and_then(|index| wizard.manifest.office.languages.get(index))
            {
                wizard.primary_language = language.tag.clone();
                wizard
                    .additional_languages
                    .retain(|tag| tag != &language.tag);
            }
            wizard_render(window, wizard);
        }
        ControlId(170) => {
            wizard.license_accepted = window.is_checked(ControlId(170));
            window.set_enabled(ID_NEXT, wizard.license_accepted);
        }
        ControlId(173) => {
            wizard.activation.use_product_gvlk = window.is_checked(ControlId(173));
            window.set_enabled(ControlId(175), !wizard.activation.use_product_gvlk);
            if !wizard.activation.use_product_gvlk {
                window.control(ControlId(175)).set_focus();
            }
        }
        ControlId(181) if wizard.page == Page::Result => {
            start_status_query(window, wizard);
        }
        ControlId(182) if wizard.page == Page::Result => {
            start_clear_kms(window, wizard);
        }
        ControlId(183) if wizard.page == Page::Result => {
            let _ = officeiso_winui::open_external(&crate::log::path().to_string_lossy());
        }
        _ => {}
    }
}

/// Copies the visible control states into the wizard selections.
fn harvest_page(window: &mut Window, wizard: &mut Wizard) {
    match wizard.page {
        Page::Products => {
            wizard.selected_products.clear();
            for (index, product) in wizard.manifest.office.products.iter().enumerate() {
                if window.is_checked(ControlId(120 + index as u16)) {
                    wizard.selected_products.push(product.id.clone());
                }
            }
        }
        Page::Components => {
            let suites: Vec<(String, Vec<String>)> = wizard
                .manifest
                .office
                .products
                .iter()
                .filter(|product| {
                    wizard.selected_products.contains(&product.id) && !product.components.is_empty()
                })
                .map(|product| {
                    (
                        product.id.clone(),
                        product.components.iter().map(|c| c.id.clone()).collect(),
                    )
                })
                .collect();
            let mut running = 0u16;
            for (product_id, component_ids) in &suites {
                let mut kept = Vec::new();
                for (index, component_id) in component_ids.iter().enumerate() {
                    if window.is_checked(ControlId(130 + running + index as u16)) {
                        kept.push(component_id.clone());
                    }
                }
                set_included_components(wizard, product_id, kept);
                running += component_ids.len() as u16;
            }
        }
        Page::Languages => {
            if let Some(language) = window
                .control(ControlId(150))
                .selected_index()
                .and_then(|index| wizard.manifest.office.languages.get(index))
            {
                wizard.primary_language = language.tag.clone();
            }
            wizard.additional_languages.clear();
            let list = window.control(ControlId(151));
            let mut index = 0usize;
            for language in &wizard.manifest.office.languages {
                if language.tag == wizard.primary_language {
                    continue;
                }
                if list.is_list_checked(index) {
                    wizard.additional_languages.push(language.tag.clone());
                }
                index += 1;
            }
        }
        Page::Architecture => {
            for (index, arch) in [Architecture::X64, Architecture::X86].iter().enumerate() {
                if window.is_checked(ControlId(160 + index as u16)) {
                    wizard.architecture = *arch;
                }
            }
            wizard.remove_msi = window.is_checked(ControlId(162));
            wizard.force_app_shutdown = window.is_checked(ControlId(163));
        }
        Page::Confirm => {
            wizard.license_accepted = window.is_checked(ControlId(170));
            harvest_activation(window, wizard);
        }
        _ => {}
    }
}

fn set_included_components(wizard: &mut Wizard, product_id: &str, components: Vec<String>) {
    if let Some(entry) = wizard
        .included_components
        .iter_mut()
        .find(|(id, _)| id == product_id)
    {
        entry.1 = components;
    } else {
        wizard
            .included_components
            .push((product_id.to_string(), components));
    }
}

/// Runs the V1-V9 rules against the current selections (DESIGN 9.5).
fn validate_current(wizard: &Wizard) -> Vec<validate::Issue> {
    validate_with_activation(wizard, None)
}

/// Like [`validate_current`], but with the activation section's V6/V7/V8
/// checks enabled when the user configured it.
fn validate_with_activation(
    wizard: &Wizard,
    activation: Option<&ActivationInput>,
) -> Vec<validate::Issue> {
    let additional: Vec<String> = wizard.additional_languages.clone();
    let context = SelectionContext {
        manifest: &wizard.manifest,
        selected_products: &wizard.selected_products,
        included_components: &wizard.included_components,
        primary_language: Some(&wizard.primary_language),
        additional_languages: &additional,
        chosen_architecture: Some(wizard.architecture),
        installed_architecture: wizard
            .environment
            .installed
            .as_ref()
            .and_then(|office| office.architecture()),
        is_arm64: wizard.environment.os_architecture
            == officeiso_winui::sysinfo::OsArchitecture::Arm64,
        activation,
        license_accepted: wizard.license_accepted,
    };
    validate::validate(&context)
}

/// The system UI language tag (LANG-like) for the primary language default.
fn system_language_tag() -> Option<String> {
    std::env::var("OFFICEISO_UI_LANG")
        .ok()
        .or_else(|| std::env::var("LANG").ok())
}

/// Leaked wizard storage shared with the command closure.
static WIZARD_SLOT: std::sync::Mutex<usize> = std::sync::Mutex::new(0);

fn wizard_slot() -> &'static mut Wizard {
    let address = *WIZARD_SLOT.lock().expect("wizard slot");
    unsafe { &mut *(address as *mut Wizard) }
}

/// Registers the leaked wizard so `wizard_on_command` can reach it.
pub(crate) fn bind_wizard(wizard: &'static mut Wizard) {
    *WIZARD_SLOT.lock().expect("wizard slot") = wizard as *mut Wizard as usize;
}

/// Builds the install plan, flips to the Installing page and runs setup on
/// a background task (2.5/2.6).
fn start_install(window: &mut Window, wizard: &mut Wizard) {
    let disc_root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let request = crate::install::build_request(
        &wizard.manifest,
        &disc_root.to_string_lossy(),
        &wizard.selected_products,
        &wizard.included_components,
        &wizard.primary_language,
        &wizard.additional_languages,
        wizard.architecture,
        wizard.remove_msi,
        wizard.force_app_shutdown,
    );
    crate::log::line(&format!(
        "install started: arch={} products={} remove_msi={} force_shutdown={}",
        request.architecture.id(),
        request
            .products
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>()
            .join(","),
        request.remove_msi,
        request.force_app_shutdown
    ));
    let config = match crate::install::write_config(&request) {
        Ok(path) => path,
        Err(error) => {
            officeiso_winui::show_error_dialog(
                wizard.title(),
                &format!(
                    "{}: {error}",
                    loc(
                        wizard.language,
                        "写入配置失败",
                        "failed to write config",
                        "設定の書き込みに失敗"
                    )
                ),
            );
            return;
        }
    };
    wizard.page = Page::Installing;
    wizard_render(window, wizard);
    window.spawn_task(1, move |emit| {
        let code = crate::install::execute(&request, &config);
        emit(officeiso_winui::TaskEvent::Done(Ok(code as u64)));
    });
}

/// Registers the background-task outcome handler.
fn handle_task(
    window: &mut Window,
    wizard: &mut Wizard,
    task_id: u32,
    event: officeiso_winui::TaskEvent,
) {
    match (task_id, event) {
        // Task 1: the setup run (2.5/2.6).
        (1, officeiso_winui::TaskEvent::Done(result)) => {
            let (success, exit_code) = match result {
                Ok(code) => (code == 0, code as u32),
                Err(_) => (false, u32::MAX),
            };
            wizard.install_outcome = Some((success, exit_code));
            wizard.page = Page::Result;
            // Auto-start the configured activation after a successful install.
            let activate_now =
                success && wizard.use_activation && activation_settings(wizard).is_configured();
            wizard_render(window, wizard);
            if activate_now {
                start_activation(window, wizard);
            }
        }
        // Tasks 2/3: activation output lines.
        (_, officeiso_winui::TaskEvent::Line(line)) => {
            activation_line(wizard, &line);
            refresh_activation_box(window, wizard);
        }
        (_, officeiso_winui::TaskEvent::Done(_)) => {
            wizard.activation_running = false;
            wizard_render(window, wizard);
        }
        _ => {}
    }
}

/// Builds the activation settings harvested from the confirm page.
fn activation_settings(wizard: &Wizard) -> crate::activate::Settings {
    crate::activate::Settings {
        kms_host: wizard.activation.kms_host.clone(),
        kms_port_text: wizard.activation.kms_port_text.clone(),
        manual_key: wizard.activation.manual_key_text.clone(),
        use_gvlk: wizard.activation.use_product_gvlk,
    }
}

/// Starts the activation sequence on a background task (task id 2); every
/// output line lands in the result page's output box via Line events.
fn start_activation(window: &mut Window, wizard: &mut Wizard) {
    let Some(ospp) = wizard.environment.ospp_path.clone() else {
        wizard.activation_output = loc(
            wizard.language,
            "未找到 ospp.vbs（Office 可能未安装成功）。",
            "ospp.vbs not found (Office may not have installed).",
            "ospp.vbs が見つかりません（Office がインストールされていない可能性があります）。",
        );
        wizard_render(window, wizard);
        return;
    };
    let settings = activation_settings(wizard);
    let selected = wizard.selected_products.clone();
    let commands = crate::activate::commands(&settings, &wizard.manifest, &selected);
    wizard.activation_running = true;
    wizard_render(window, wizard);
    window.spawn_task(2, move |emit| {
        for command in &commands {
            let (_heading, _code, _lines) = crate::activate::run_one(&ospp, command, |line| {
                emit(officeiso_winui::TaskEvent::Line(line))
            });
            let _ = (_heading, _code, _lines);
        }
        emit(officeiso_winui::TaskEvent::Done(Ok(0)));
    });
}

/// "清除 KMS 设置" (remhst) on a background task (task id 3).
fn start_clear_kms(window: &mut Window, wizard: &mut Wizard) {
    let Some(ospp) = wizard.environment.ospp_path.clone() else {
        return;
    };
    let commands = crate::activate::clear_commands();
    wizard.activation_running = true;
    wizard_render(window, wizard);
    window.spawn_task(3, move |emit| {
        for command in &commands {
            crate::activate::run_one(&ospp, command, |line| {
                emit(officeiso_winui::TaskEvent::Line(line))
            });
        }
        emit(officeiso_winui::TaskEvent::Done(Ok(0)));
    });
}

/// Appends one activation output line to the wizard's buffer and refreshes
/// the output box (the task thread sends these via Line events).
fn activation_line(wizard: &mut Wizard, line: &str) {
    wizard.activation_output.push_str(line);
    wizard.activation_output.push('\n');
}

/// Pushes the activation buffer into the output box (task-line updates).
fn refresh_activation_box(window: &mut Window, wizard: &Wizard) {
    let id = ControlId(180);
    if let Some(text) = window.text_if_present(id) {
        let _ = text;
        window.set_text(id, &wizard.activation_output);
    }
}

/// Confirm-page activation harvest; returns the same settings for reuse.
fn harvest_activation(window: &mut Window, wizard: &mut Wizard) {
    if let Some(text) = window.text_if_present(ControlId(171)) {
        wizard.activation.kms_host = text;
    }
    if let Some(text) = window.text_if_present(ControlId(172)) {
        wizard.activation.kms_port_text = text;
    }
    if let Some(text) = window.text_if_present(ControlId(175)) {
        wizard.activation.manual_key_text = text;
    }
    wizard.activation.use_product_gvlk = window.is_checked(ControlId(173));
}

/// Runs a dstatusall-only query (查看许可证状态 button).
fn start_status_query(window: &mut Window, wizard: &mut Wizard) {
    let Some(ospp) = wizard.environment.ospp_path.clone() else {
        return;
    };
    let commands = vec![crate::activate::OsppCommand {
        args: vec!["/dstatusall".to_string()],
        heading: "license status".to_string(),
    }];
    wizard.activation_running = true;
    wizard_render(window, wizard);
    window.spawn_task(3, move |emit| {
        for command in &commands {
            crate::activate::run_one(&ospp, command, |line| {
                emit(officeiso_winui::TaskEvent::Line(line))
            });
        }
        emit(officeiso_winui::TaskEvent::Done(Ok(0)));
    });
}

/// QR code embedded at build time (DESIGN 9.9).
const QR_JPG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/qr.jpg"));

/// Opens the About window (DESIGN 9.9): QR code, version, disc info,
/// project URL and license. Independent window; closing it keeps the
/// wizard running.
fn open_about(_window: &mut Window, wizard: &mut Wizard) {
    let language = wizard.language;
    let title = loc(language, "关于", "About", "バージョン情報");
    let mut about = match Window::new(&title, 480, 470, language) {
        Ok(about) => about,
        Err(_) => return,
    };
    about.set_chrome(Chrome {
        title: "OfficeInstaller".into(),
        subtitle: loc(
            language,
            "Office LTSC 离线安装向导",
            "Offline setup wizard for Office LTSC",
            "Office LTSC オフライン セットアップ",
        ),
        steps: Vec::new(),
        active: None,
    });

    let qr_path = crate::log::run_dir().join("qr.jpg");
    if !qr_path.is_file() {
        let _ = std::fs::write(&qr_path, QR_JPG);
    }
    about.add_card(Rect {
        x: 24,
        y: 156,
        w: 432,
        h: 250,
    });
    about
        .add_fixed(
            ControlId(1),
            Kind::Picture,
            "",
            Place::At(Rect {
                x: 46,
                y: 178,
                w: 96,
                h: 96,
            }),
        )
        .expect("qr");
    about.control(ControlId(1)).set_picture_file(&qr_path);

    let version = format!(
        "OfficeInstaller {} ({})",
        env!("CARGO_PKG_VERSION"),
        option_env!("OFFICEISO_BUILD_DATE").unwrap_or("dev")
    );
    about
        .add_label(
            ControlId(2),
            &version,
            Role::Heading,
            Place::At(Rect {
                x: 158,
                y: 180,
                w: 280,
                h: 26,
            }),
        )
        .expect("version");
    about
        .add_label(
            ControlId(3),
            &format!(
                "{}: LTSC {}  ·  {}",
                loc(language, "光盘", "Disc", "ディスク"),
                wizard.manifest.office.ltsc_year,
                wizard.manifest.office.build
            ),
            Role::Muted,
            Place::At(Rect {
                x: 158,
                y: 210,
                w: 280,
                h: 20,
            }),
        )
        .expect("disc");
    about
        .add_label(
            ControlId(4),
            &format!(
                "{}: {} {} @ {}",
                loc(language, "由制作端构建", "Built with", "作成ツール"),
                wizard.manifest.built_by.tool,
                wizard.manifest.built_by.version,
                wizard.manifest.built_by.at
            ),
            Role::Small,
            Place::At(Rect {
                x: 46,
                y: 288,
                w: 388,
                h: 40,
            }),
        )
        .expect("built");
    about
        .add_label(
            ControlId(5),
            officeiso_winui::PROJECT_URL,
            Role::Link,
            Place::At(Rect {
                x: 46,
                y: 334,
                w: 388,
                h: 22,
            }),
        )
        .expect("url");
    about
        .add_label(
            ControlId(6),
            "GPL-3.0-or-later",
            Role::Muted,
            Place::At(Rect {
                x: 46,
                y: 360,
                w: 388,
                h: 20,
            }),
        )
        .expect("license");

    let open_url = loc(
        language,
        "打开项目页面",
        "Open project page",
        "プロジェクト ページを開く",
    );
    let open_license = loc(
        language,
        "查看许可证全文",
        "View license",
        "ライセンス全文を表示",
    );
    about
        .add_fixed(
            ControlId(7),
            Kind::Button,
            &open_url,
            Place::At(Rect {
                x: 46,
                y: 406,
                w: 150,
                h: BUTTON_H,
            }),
        )
        .expect("url button");
    about
        .add_fixed(
            ControlId(8),
            Kind::Button,
            &open_license,
            Place::At(Rect {
                x: 206,
                y: 406,
                w: 150,
                h: BUTTON_H,
            }),
        )
        .expect("license button");
    about
        .add_fixed(
            ControlId(9),
            Kind::Button,
            &loc(language, "关闭", "Close", "閉じる"),
            Place::At(Rect {
                x: 356,
                y: 406,
                w: 100,
                h: BUTTON_H,
            }),
        )
        .expect("close");

    about.set_on_command(Box::new(move |window, id, _code| match id {
        ControlId(7) => {
            let _ = officeiso_winui::open_external(officeiso_winui::PROJECT_URL);
        }
        ControlId(8) => {
            let disc_license = std::env::current_dir()
                .unwrap_or_default()
                .join("LICENSE.txt");
            let target = if disc_license.is_file() {
                disc_license
            } else {
                crate::log::run_dir().join("LICENSE.txt")
            };
            let _ = officeiso_winui::open_external(&target.to_string_lossy());
        }
        ControlId(9) => window.close(),
        _ => {}
    }));
    about.relayout();
    about.show();
}
