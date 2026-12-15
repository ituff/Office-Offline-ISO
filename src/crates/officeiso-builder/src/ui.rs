//! Builder wizard (DESIGN 8.1): welcome → version/build → products →
//! languages → output → summary → progress → done, plus About.
//!
//! The layout is explicit (logical 96-DPI coordinates): a chrome header
//! with the step strip, white cards, and a footer with the primary action.

use officeiso_core::UiLanguage;
use officeiso_core::catalog;
use officeiso_core::manifest::Architecture;
use officeiso_winui::{Chrome, ControlId, Kind, Place, Rect, Role, Window};

const W: i32 = 940;
const H: i32 = 720;
const TOP: i32 = 156;
const SIDE: i32 = 24;
const INNER: i32 = W - 2 * SIDE;
const FOOTER_Y: i32 = H - 76 + 21;
const BUTTON_W: i32 = 104;
const BUTTON_H: i32 = 34;

const ID_NEXT: ControlId = ControlId(10);
const ID_BACK: ControlId = ControlId(11);
const ID_ABOUT: ControlId = ControlId(12);
const ID_UPDATE: ControlId = ControlId(13);
const ID_CANCEL: ControlId = ControlId(14);
const ID_CLEAR_CACHE: ControlId = ControlId(22);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Welcome,
    Version,
    Products,
    Languages,
    Output,
    Summary,
    Progress,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NetStatus {
    Checking,
    Ok,
    Fail,
}

#[derive(Clone)]
struct BuildInfo {
    version: String,
    date: String,
}

struct DoneInfo {
    ok: bool,
    headline: String,
    path: String,
    size: String,
    hash: String,
}

/// Builder selections (DESIGN 8.2).
pub struct Builder {
    language: UiLanguage,
    page: Page,
    ltsc_year: u16,
    build: String,
    builds: Vec<BuildInfo>,
    builds_for: Option<u16>,
    architectures: Vec<Architecture>,
    products: Vec<String>,
    default_products: Vec<String>,
    languages: Vec<String>,
    language_filter: String,
    filtered: Vec<String>,
    volume_label: String,
    output_dir: String,
    output_name: String,
    cache_dir: String,
    net: NetStatus,
    progress_step: usize,
    progress_done: Vec<bool>,
    progress_failed: bool,
    progress_fraction: Option<f32>,
    progress_log: Vec<String>,
    done: Option<DoneInfo>,
    latest_version: Option<String>,
    clear_message: Option<String>,
    cancel: crate::pipeline::Cancel,
}

/// Snapshot handed to the background pipeline (owned, Send).
#[derive(Clone)]
pub struct PipelineInput {
    /// UI language for the progress page and log lines.
    pub language: UiLanguage,
    pub ltsc_year: u16,
    pub build: String,
    pub architectures: Vec<Architecture>,
    pub products: Vec<String>,
    pub default_products: Vec<String>,
    pub languages: Vec<String>,
    pub volume_label: String,
    pub output_dir: String,
    pub output_name: String,
    pub cache_dir: String,
}

impl Builder {
    fn pipeline_input(&self) -> PipelineInput {
        PipelineInput {
            language: self.language,
            ltsc_year: self.ltsc_year,
            build: self.build.clone(),
            architectures: self.architectures.clone(),
            products: self.products.clone(),
            default_products: self.default_products.clone(),
            languages: self.languages.clone(),
            volume_label: self.volume_label.clone(),
            output_dir: self.output_dir.clone(),
            output_name: self.output_name.clone(),
            cache_dir: self.cache_dir.clone(),
        }
    }
}

fn cache_root() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("OfficeIsoBuilder")
}

pub fn open(language: UiLanguage) {
    let cache = cache_root();
    // Screenshot/QA aid: open straight on a page (`OFFICEISO_START_PAGE`).
    let start_page = match std::env::var("OFFICEISO_START_PAGE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "version" => Page::Version,
        "products" => Page::Products,
        "languages" => Page::Languages,
        "output" => Page::Output,
        "summary" => Page::Summary,
        "progress" => Page::Progress,
        "done" => Page::Done,
        _ => Page::Welcome,
    };
    let mut state = Box::new(Builder {
        language,
        page: start_page,
        ltsc_year: 2024,
        build: String::new(), // empty = latest
        builds: Vec::new(),
        builds_for: None,
        architectures: vec![Architecture::X64, Architecture::X86],
        products: catalog::products_for_year(2024)
            .iter()
            .filter(|p| p.default_selected)
            .map(|p| p.id.to_string())
            .collect(),
        default_products: catalog::products_for_year(2024)
            .iter()
            .filter(|p| p.default_selected)
            .map(|p| p.id.to_string())
            .collect(),
        languages: vec!["zh-cn".into(), "en-us".into()],
        language_filter: String::new(),
        filtered: Vec::new(),
        volume_label: "OLTSC2024".into(),
        output_dir: default_output_dir(),
        output_name: String::new(),
        cache_dir: cache.to_string_lossy().to_string(),
        net: NetStatus::Checking,
        progress_step: 0,
        progress_done: vec![false; crate::pipeline::STEP_COUNT],
        progress_failed: false,
        progress_fraction: None,
        progress_log: Vec::new(),
        done: None,
        latest_version: None,
        clear_message: None,
        cancel: crate::pipeline::Cancel::new(),
    });
    if start_page == Page::Done {
        // Screenshot aid only: a plausible result so the page can be
        // inspected without running a 4 GB build.
        state.done = Some(DoneInfo {
            ok: true,
            headline: state.loc("制作完成", "Build finished", "作成完了"),
            path: r"D:\ISO\Office_LTSC_2024_x64+x86_2langs_16.0.17932.21140.iso".into(),
            size: "4.11 GB".into(),
            hash: "BC95966B1A0F4C2E9D7A5B3C8E1F0A2D4C6B8E0F2A4C6E8B0D2F4A6C8E0B2D4F".into(),
        });
    }
    let builder = Box::leak(state);

    let title = officeiso_core::i18n::text(
        language,
        "Office LTSC ISO 制作工具",
        "Office LTSC ISO Builder",
        "Office LTSC ISO 作成ツール",
    );
    let mut window = Window::new(&title, W, H, language).expect("builder window");
    bind(builder);
    window.set_on_command(Box::new(on_command));
    window.set_on_task(Box::new(on_task));
    render(&mut window, builder_slot());
    window.show();
    probe_network(&window);
    probe_update(&window);
    if std::env::var_os("OFFICEISO_OPEN_UPDATE").is_some() {
        crate::update_ui::open(language);
    }
    officeiso_winui::run_message_loop();
}

fn default_output_dir() -> String {
    std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .map(|home| home.join("Desktop").to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string())
}

fn arch_dir(arch: &Architecture) -> &'static str {
    match arch {
        Architecture::X64 => "x64",
        Architecture::X86 => "x86",
    }
}

fn tree_bytes(path: &std::path::Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let meta = match entry.metadata() {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            if meta.is_dir() {
                total += tree_bytes(&entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    total
}

fn human_gb(bytes: u64) -> String {
    format!("{:.2} GB", bytes as f64 / 1e9)
}

/// Leaked builder storage shared with the command closure.
static SLOT: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
fn bind(builder: &'static mut Builder) {
    *SLOT.lock().expect("builder slot") = builder as *mut Builder as usize;
}
fn builder_slot() -> &'static mut Builder {
    let address = *SLOT.lock().expect("builder slot");
    unsafe { &mut *(address as *mut Builder) }
}

// ---------------------------------------------------------------------------
// Localization helpers
// ---------------------------------------------------------------------------

impl Builder {
    /// Localized fixed strings (zh/en/ja inline, the rest via `i18n`).
    fn loc(&self, zh: &str, en: &str, ja: &str) -> String {
        officeiso_core::i18n::text(self.language, zh, en, ja)
    }

    fn page_subtitle(&self) -> String {
        match self.page {
            Page::Welcome => self.loc(
                "先确认环境与缓存位置，再开始选择内容。",
                "Check the environment and cache folder before choosing content.",
                "環境とキャッシュの場所を確認してから選択を始めます。",
            ),
            Page::Version => self.loc(
                "选择 LTSC 版本、build 与架构。",
                "Pick the LTSC version, build and architectures.",
                "LTSC バージョン、ビルド、アーキテクチャを選択します。",
            ),
            Page::Products => self.loc(
                "决定安装界面里展示哪些产品，以及哪些默认勾选。",
                "Choose the products shown by the installer and their defaults.",
                "インストーラーに表示する製品と既定の選択を決めます。",
            ),
            Page::Languages => self.loc(
                "第一个选中的语言是 Office 界面语言，其余作为语言包。",
                "The first selected language is the Office UI language; the rest become language packs.",
                "最初に選んだ言語が Office の UI 言語、残りは言語パックです。",
            ),
            Page::Output => self.loc(
                "设置卷标、输出目录与文件名。",
                "Set the volume label, output folder and file name.",
                "ボリューム ラベル、出力先、ファイル名を設定します。",
            ),
            Page::Summary => self.loc(
                "核对全部选择，然后开始制作。",
                "Review the selections, then build.",
                "選択内容を確認して作成します。",
            ),
            Page::Progress => self.loc(
                "正在下载并打包，可以随时取消。",
                "Downloading and packing; you can cancel at any time.",
                "ダウンロードと作成中です。いつでもキャンセルできます。",
            ),
            Page::Done => self.loc(
                "制作结束。",
                "The build has finished.",
                "作成が完了しました。",
            ),
        }
    }

    fn product_name(&self, product_id: &str) -> String {
        catalog::product_by_id(product_id)
            .map(|p| p.name.get(self.language).to_string())
            .unwrap_or_else(|| product_id.to_string())
    }

    fn language_name(&self, tag: &str) -> String {
        catalog::languages::LANGUAGES
            .iter()
            .find(|l| l.tag == tag)
            .map(|l| l.name.get(self.language).to_string())
            .unwrap_or_else(|| tag.to_string())
    }

    fn cache_path(&self) -> std::path::PathBuf {
        let text = self.cache_dir.trim();
        if text.is_empty() {
            cache_root()
        } else {
            std::path::PathBuf::from(text)
        }
    }

    /// Footer update button: mentions a newer release once the start-up
    /// check has found one.
    fn update_button_label(&self) -> String {
        match &self.latest_version {
            Some(version) if crate::update::is_newer(version, crate::update::CURRENT_VERSION) => {
                self.loc(
                    &format!("发现新版本 {version}"),
                    &format!("Update {version} available"),
                    &format!("新バージョン {version} があります"),
                )
            }
            _ => self.loc("检查更新", "Check updates", "更新を確認"),
        }
    }

    /// Estimated ISO size from the cached payload, when present.
    fn estimate(&self) -> String {
        let channel = catalog::version_by_year(self.ltsc_year)
            .map(|v| v.channel)
            .unwrap_or("PerpetualVL2024");
        let mut total = 0u64;
        let mut found = false;
        for arch in &self.architectures {
            let dir = self
                .cache_path()
                .join("cache")
                .join(channel)
                .join(arch_dir(arch));
            if dir.is_dir() {
                found = true;
                total += tree_bytes(&dir);
            }
        }
        if found {
            format!(
                "{} ({})",
                human_gb(total),
                self.loc("来自缓存", "from cache", "キャッシュから")
            )
        } else {
            self.loc(
                "未知（尚未下载）",
                "unknown (not downloaded yet)",
                "不明（未ダウンロード）",
            )
        }
    }

    fn resolved_name(&self) -> String {
        if !self.output_name.trim().is_empty() {
            return self.output_name.trim().to_string();
        }
        let build = if self.build.trim().is_empty() {
            self.builds
                .first()
                .map(|b| b.version.clone())
                .unwrap_or_else(|| "latest".into())
        } else {
            self.build.trim().to_string()
        };
        format!(
            "Office_LTSC_{}_{}_{}langs_{}.iso",
            self.ltsc_year,
            self.architectures
                .iter()
                .map(|a| if *a == Architecture::X64 {
                    "x64"
                } else {
                    "x86"
                })
                .collect::<Vec<_>>()
                .join("+"),
            self.languages.len(),
            build
        )
    }

    fn language_matches(&self, tag: &str, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        let needle = needle.to_lowercase();
        if tag.to_lowercase().contains(&needle) {
            return true;
        }
        catalog::languages::LANGUAGES
            .iter()
            .find(|l| l.tag == tag)
            .map(|l| {
                l.name.zh.to_lowercase().contains(&needle)
                    || l.name.en.to_lowercase().contains(&needle)
                    || l.name.ja.to_lowercase().contains(&needle)
            })
            .unwrap_or(false)
    }

    fn refresh_filter(&mut self) {
        let needle = self.language_filter.trim().to_lowercase();
        self.filtered = catalog::languages::LANGUAGES
            .iter()
            .map(|l| l.tag.to_string())
            .filter(|tag| self.language_matches(tag, &needle))
            .collect();
    }
}

// ---------------------------------------------------------------------------
// Page rendering
// ---------------------------------------------------------------------------

fn render(window: &mut Window, builder: &mut Builder) {
    window.reset_page();
    let steps = vec![
        builder.loc("版本", "Version", "バージョン"),
        builder.loc("产品", "Products", "製品"),
        builder.loc("语言", "Languages", "言語"),
        builder.loc("输出", "Output", "出力"),
        builder.loc("摘要", "Summary", "概要"),
    ];
    let active = match builder.page {
        Page::Version => Some(0),
        Page::Products => Some(1),
        Page::Languages => Some(2),
        Page::Output => Some(3),
        Page::Summary => Some(4),
        _ => None,
    };
    window.set_chrome(Chrome {
        title: builder.loc(
            "Office LTSC ISO 制作工具",
            "Office LTSC ISO Builder",
            "Office LTSC ISO 作成ツール",
        ),
        subtitle: builder.page_subtitle(),
        steps,
        active,
    });

    match builder.page {
        Page::Welcome => render_welcome(window, builder),
        Page::Version => render_version(window, builder),
        Page::Products => render_products(window, builder),
        Page::Languages => render_languages(window, builder),
        Page::Output => render_output(window, builder),
        Page::Summary => render_summary(window, builder),
        Page::Progress => render_progress(window, builder),
        Page::Done => render_done(window, builder),
    }
    render_footer(window, builder);
    window.relayout();
}

fn card(window: &mut Window, x: i32, y: i32, w: i32, h: i32) {
    window.add_card(Rect { x, y, w, h });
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
                w: 400,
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

fn render_footer(window: &mut Window, builder: &Builder) {
    let back_label = builder.loc("上一步", "Back", "戻る");
    window
        .add_fixed(
            ID_BACK,
            Kind::Button,
            &back_label,
            Place::At(Rect {
                x: SIDE,
                y: FOOTER_Y,
                w: BUTTON_W,
                h: BUTTON_H,
            }),
        )
        .expect("back");
    window.set_enabled(
        ID_BACK,
        !matches!(builder.page, Page::Welcome | Page::Progress | Page::Done),
    );

    let about_label = builder.loc("关于", "About", "バージョン情報");
    window
        .add_fixed(
            ID_ABOUT,
            Kind::Button,
            &about_label,
            Place::At(Rect {
                x: SIDE + BUTTON_W + 10,
                y: FOOTER_Y,
                w: BUTTON_W,
                h: BUTTON_H,
            }),
        )
        .expect("about");

    let update_label = builder.update_button_label();
    window
        .add_fixed(
            ID_UPDATE,
            Kind::Button,
            &update_label,
            Place::At(Rect {
                x: SIDE + 2 * (BUTTON_W + 10),
                y: FOOTER_Y,
                w: 170,
                h: BUTTON_H,
            }),
        )
        .expect("update");
    window.set_enabled(ID_UPDATE, builder.page != Page::Progress);

    if builder.page == Page::Progress {
        let cancel_label = builder.loc("取消制作", "Cancel", "キャンセル");
        window
            .add_fixed(
                ID_CANCEL,
                Kind::Button,
                &cancel_label,
                Place::At(Rect {
                    x: W - SIDE - 120,
                    y: FOOTER_Y,
                    w: 120,
                    h: BUTTON_H,
                }),
            )
            .expect("cancel");
        window.set_enabled(ID_CANCEL, !builder.cancel.is_cancelled());
        return;
    }

    let (next_label, primary) = match builder.page {
        Page::Summary => (builder.loc("开始制作", "Build ISO", "ISO を作成"), true),
        Page::Done => (builder.loc("关闭", "Close", "閉じる"), true),
        _ => (builder.loc("下一步", "Next", "次へ"), true),
    };
    let width = if builder.page == Page::Done { 96 } else { 120 };
    window
        .add_fixed(
            ID_NEXT,
            Kind::Button,
            &next_label,
            Place::At(Rect {
                x: W - SIDE - width,
                y: FOOTER_Y,
                w: width,
                h: BUTTON_H,
            }),
        )
        .expect("next");
    window.set_primary(ID_NEXT, primary);
}

/// Removes the builder-managed cache subfolders under `root` and returns
/// the number of bytes freed. Other files in `root` are left alone.
fn clear_cache_dir(root: &std::path::Path) -> Result<u64, String> {
    let mut freed = 0u64;
    for name in ["cache", "staging", "odt", "logs"] {
        let dir = root.join(name);
        if dir.is_dir() {
            freed += tree_bytes(&dir);
            std::fs::remove_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        }
    }
    Ok(freed)
}

fn render_welcome(window: &mut Window, builder: &Builder) {
    card(window, SIDE, TOP, INNER, 236);
    heading(
        window,
        101,
        &builder.loc("准备情况", "Readiness", "準備状況"),
        SIDE + 22,
        TOP + 20,
    );

    let net = match builder.net {
        NetStatus::Checking => builder.loc("检测中…", "checking…", "確認中…"),
        NetStatus::Ok => builder.loc("可用", "available", "利用可能"),
        NetStatus::Fail => builder.loc(
            "不可用（将使用缓存）",
            "unavailable (cache only)",
            "利用不可（キャッシュのみ）",
        ),
    };
    let disk = officeiso_winui::sysinfo::disk_free_for_path(std::path::Path::new(
        builder.output_dir.trim(),
    ));
    let cache_bytes = tree_bytes(&builder.cache_path().join("cache"));
    let odt_path = builder.cache_path().join("odt").join("setup.exe");
    let odt = if odt_path.is_file() {
        officeiso_winui::sysinfo::file_version(&odt_path)
            .map(|v| format!("{} v{v}", builder.loc("已缓存", "cached", "キャッシュ済み")))
            .unwrap_or_else(|| builder.loc("已缓存", "cached", "キャッシュ済み"))
    } else {
        builder.loc(
            "未缓存（首次制作时下载）",
            "not cached (downloaded on first build)",
            "未キャッシュ（初回にダウンロード）",
        )
    };

    let rows = [
        (builder.loc("网络", "Network", "ネットワーク"), net),
        (
            builder.loc("输出磁盘剩余", "Free on output disk", "出力先の空き"),
            human_gb(disk),
        ),
        (
            builder.loc("缓存占用", "Cache size", "キャッシュ使用量"),
            human_gb(cache_bytes),
        ),
        (builder.loc("ODT", "ODT", "ODT"), odt),
    ];
    for (index, (key, value)) in rows.iter().enumerate() {
        let y = TOP + 58 + index as i32 * 38;
        label(
            window,
            110 + index as u16,
            key,
            Role::Muted,
            SIDE + 22,
            y,
            170,
            22,
        );
        label(
            window,
            120 + index as u16,
            value,
            Role::Body,
            SIDE + 200,
            y,
            540,
            22,
        );
    }
    let clear = builder.loc("清理缓存", "Clear cache", "キャッシュ削除");
    window
        .add_fixed(
            ID_CLEAR_CACHE,
            Kind::Button,
            &clear,
            Place::At(Rect {
                x: SIDE + INNER - 22 - 120,
                y: TOP + 131,
                w: 120,
                h: 28,
            }),
        )
        .expect("clear cache");
    if let Some(message) = &builder.clear_message {
        label(
            window,
            131,
            message,
            Role::Small,
            SIDE + 22,
            TOP + 200,
            INNER - 44,
            22,
        );
    }

    card(window, SIDE, TOP + 250, INNER, 104);
    heading(
        window,
        102,
        &builder.loc("缓存目录", "Cache folder", "キャッシュ フォルダー"),
        SIDE + 22,
        TOP + 268,
    );
    window
        .add_fixed(
            ControlId(20),
            Kind::SingleLine,
            &builder.cache_dir,
            Place::At(Rect {
                x: SIDE + 22,
                y: TOP + 298,
                w: 700,
                h: 30,
            }),
        )
        .expect("cache edit");
    let browse = builder.loc("浏览…", "Browse…", "参照…");
    window
        .add_fixed(
            ControlId(21),
            Kind::Button,
            &browse,
            Place::At(Rect {
                x: SIDE + 734,
                y: TOP + 296,
                w: 112,
                h: BUTTON_H,
            }),
        )
        .expect("cache browse");

    card(window, SIDE, TOP + 368, INNER, 120);
    label(
        window,
        103,
        &builder.loc(
            "首次制作会通过微软官方 ODT 下载 4–8 GB 安装文件，之后复用缓存。\r\n缓存目录可放在空间充足的磁盘；安装端在光盘内离线运行，不需要网络。",
            "The first build downloads 4–8 GB through Microsoft's ODT and reuses the cache afterwards.\r\nKeep the cache on a drive with room; the installer runs offline from the disc.",
            "初回は Microsoft の ODT で 4〜8 GB をダウンロードし、以降はキャッシュを再利用します。\r\nキャッシュは空きのあるドライブに置いてください。インストーラーはディスクからオフラインで動作します。",
        ),
        Role::Muted,
        SIDE + 22,
        TOP + 388,
        INNER - 44,
        84,
    );
}

fn render_version(window: &mut Window, builder: &mut Builder) {
    card(window, SIDE, TOP, 430, 470);
    heading(
        window,
        101,
        &builder.loc("LTSC 版本", "LTSC version", "LTSC バージョン"),
        SIDE + 22,
        TOP + 20,
    );
    for (index, version) in catalog::VERSIONS.iter().enumerate() {
        let status = match version.status {
            catalog::SupportStatus::Supported => {
                builder.loc("在支持期内", "in support", "サポート中")
            }
            catalog::SupportStatus::MainstreamOnly => {
                builder.loc("仅有主流支持", "mainstream only", "メインストリームのみ")
            }
            catalog::SupportStatus::EndOfSupport => {
                builder.loc("已停止支持", "out of support", "サポート終了")
            }
        };
        let text = format!("LTSC {}  ·  {status}", version.year);
        let id = ControlId(110 + index as u16);
        window
            .add_fixed(
                id,
                Kind::RadioButton,
                &text,
                Place::At(Rect {
                    x: SIDE + 24,
                    y: TOP + 58 + index as i32 * 38,
                    w: 380,
                    h: 24,
                }),
            )
            .expect("version radio");
    }
    // One click moves the tick: `BM_SETCHECK` leaves the previous radio on.
    if let Some(index) = catalog::VERSIONS
        .iter()
        .position(|version| version.year == builder.ltsc_year)
    {
        window.select_radio(ControlId(110 + index as u16));
    }

    heading(
        window,
        102,
        &builder.loc("架构", "Architectures", "アーキテクチャ"),
        SIDE + 22,
        TOP + 188,
    );
    for (index, arch) in [Architecture::X64, Architecture::X86].iter().enumerate() {
        let text = if *arch == Architecture::X64 {
            builder.loc("64 位（x64）", "64-bit (x64)", "64 ビット (x64)")
        } else {
            builder.loc("32 位（x86）", "32-bit (x86)", "32 ビット (x86)")
        };
        let id = ControlId(122 + index as u16);
        window
            .add_fixed(
                id,
                Kind::CheckBox,
                &text,
                Place::At(Rect {
                    x: SIDE + 24,
                    y: TOP + 222 + index as i32 * 36,
                    w: 300,
                    h: 24,
                }),
            )
            .expect("arch check");
        window.set_checked(id, builder.architectures.contains(arch));
    }
    label(
        window,
        104,
        &builder.loc(
            "两种架构可放进同一张光盘，互不干扰。",
            "Both architectures can share one disc without conflicts.",
            "両方のアーキテクチャを 1 枚のディスクに収録できます。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 310,
        380,
        40,
    );

    card(window, SIDE + 446, TOP, 446, 470);
    heading(
        window,
        105,
        &builder.loc("Build", "Build", "ビルド"),
        SIDE + 468,
        TOP + 20,
    );
    if builder.builds_for != Some(builder.ltsc_year) {
        builder.builds = load_builds(builder.ltsc_year);
        builder.builds_for = Some(builder.ltsc_year);
        if !builder.builds.is_empty() && builder.build.trim().is_empty() {
            builder.build = String::new();
        }
    }
    let mut items = vec![builder.loc("最新（推荐）", "Latest (recommended)", "最新（推奨）")];
    for info in &builder.builds {
        items.push(format!("{}  ·  {}", info.version, info.date));
    }
    let selected = if builder.build.trim().is_empty() {
        0
    } else {
        builder
            .builds
            .iter()
            .position(|info| info.version == builder.build.trim())
            .map(|index| index + 1)
            .unwrap_or(0)
    };
    window
        .add_fixed(
            ControlId(120),
            Kind::ComboBox,
            "",
            Place::At(Rect {
                x: SIDE + 468,
                y: TOP + 52,
                w: 402,
                h: 260,
            }),
        )
        .expect("build combo");
    window.control(ControlId(120)).set_items(&items, selected);
    label(
        window,
        106,
        &builder.loc(
            "默认使用微软当前最新 build；也可以锁定历史版本，保证每次制作内容一致。",
            "The newest build is used by default; pin an older one to keep builds identical.",
            "既定では最新ビルドを使用します。過去のビルドを固定することもできます。",
        ),
        Role::Small,
        SIDE + 468,
        TOP + 92,
        402,
        60,
    );
    let build_note = if builder.builds.is_empty() {
        builder.loc(
            "版本接口不可用，只提供“最新”。",
            "Release API unavailable; only “latest” is offered.",
            "リリース API を利用できないため「最新」のみです。",
        )
    } else {
        format!(
            "{} {}",
            builder.loc("可用 build:", "builds:", "ビルド:"),
            builder.builds.len()
        )
    };
    label(
        window,
        107,
        &build_note,
        Role::Muted,
        SIDE + 468,
        TOP + 156,
        402,
        24,
    );

    heading(
        window,
        108,
        &builder.loc("缓存位置", "Cache location", "キャッシュの場所"),
        SIDE + 468,
        TOP + 208,
    );
    label(
        window,
        109,
        &builder.cache_dir,
        Role::Mono,
        SIDE + 468,
        TOP + 240,
        402,
        48,
    );
    label(
        window,
        113,
        &builder.loc(
            "可在欢迎页修改。",
            "Change it on the welcome page.",
            "ようこそ画面で変更できます。",
        ),
        Role::Small,
        SIDE + 468,
        TOP + 296,
        402,
        24,
    );
}

fn render_products(window: &mut Window, builder: &Builder) {
    card(window, SIDE, TOP, INNER, 470);
    heading(
        window,
        101,
        &builder.loc("产品", "Products", "製品"),
        SIDE + 22,
        TOP + 20,
    );
    label(
        window,
        102,
        &builder.loc("产品", "Product", "製品"),
        Role::Small,
        SIDE + 24,
        TOP + 58,
        420,
        20,
    );
    label(
        window,
        103,
        &builder.loc("包含在光盘", "On the disc", "ディスクに収録"),
        Role::Small,
        SIDE + 534,
        TOP + 58,
        120,
        20,
    );
    label(
        window,
        104,
        &builder.loc("安装时默认勾选", "Default selected", "既定で選択"),
        Role::Small,
        SIDE + 694,
        TOP + 58,
        160,
        20,
    );
    for (index, product) in catalog::products_for_year(builder.ltsc_year)
        .iter()
        .enumerate()
    {
        let y = TOP + 90 + index as i32 * 46;
        label(
            window,
            110 + index as u16,
            product.name.get(builder.language),
            Role::Body,
            SIDE + 24,
            y + 2,
            470,
            24,
        );
        let include = ControlId(120 + index as u16);
        window
            .add_fixed(
                include,
                Kind::CheckBox,
                "",
                Place::At(Rect {
                    x: SIDE + 534,
                    y,
                    w: 24,
                    h: 24,
                }),
            )
            .expect("include");
        let included = builder.products.iter().any(|p| p == product.id);
        window.set_checked(include, included);
        let default = ControlId(130 + index as u16);
        window
            .add_fixed(
                default,
                Kind::CheckBox,
                "",
                Place::At(Rect {
                    x: SIDE + 694,
                    y,
                    w: 24,
                    h: 24,
                }),
            )
            .expect("default");
        window.set_checked(
            default,
            included && builder.default_products.iter().any(|p| p == product.id),
        );
        window.set_enabled(default, included);
    }
    label(
        window,
        105,
        &builder.loc(
            "勾选产品不改变 ISO 体积（所有批量产品共用一个载荷）；默认勾选决定安装向导打开时的初始状态。",
            "The selection does not change the ISO size (volume products share one payload); the default drives the installer's initial state.",
            "選択は ISO サイズに影響しません（ボリューム製品は 1 つのペイロードを共有）。既定はインストーラーの初期状態になります。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 396,
        INNER - 48,
        48,
    );
}

fn render_languages(window: &mut Window, builder: &mut Builder) {
    card(window, SIDE, TOP, 560, 470);
    heading(
        window,
        101,
        &builder.loc("语言", "Languages", "言語"),
        SIDE + 22,
        TOP + 20,
    );
    if builder.filtered.is_empty() {
        builder.refresh_filter();
    }
    label(
        window,
        105,
        &builder.loc("搜索", "Search", "検索"),
        Role::Muted,
        SIDE + 22,
        TOP + 58,
        52,
        20,
    );
    window
        .add_fixed(
            ControlId(130),
            Kind::SingleLine,
            &builder.language_filter,
            Place::At(Rect {
                x: SIDE + 78,
                y: TOP + 52,
                w: 320,
                h: 30,
            }),
        )
        .expect("search");
    label(
        window,
        106,
        &builder.loc(
            "例：中文 / zh-cn",
            "e.g. Chinese / zh-cn",
            "例: 日本語 / ja-jp",
        ),
        Role::Small,
        SIDE + 408,
        TOP + 58,
        140,
        20,
    );

    let presets: [(&str, &str, &str, &[&str]); 5] = [
        ("简中", "ZH-CN", "簡体", &["zh-cn"]),
        ("繁中", "ZH-TW", "繁体", &["zh-tw"]),
        ("English", "English", "English", &["en-us"]),
        ("日本語", "日本語", "日本語", &["ja-jp"]),
        (
            "中英日",
            "ZH+EN+JA",
            "ZH+EN+JA",
            &["zh-cn", "en-us", "ja-jp"],
        ),
    ];
    for (index, (zh, en, ja, tags)) in presets.iter().enumerate() {
        let id = ControlId(140 + index as u16);
        let text = builder.loc(zh, en, ja);
        window
            .add_fixed(
                id,
                Kind::Button,
                &text,
                Place::At(Rect {
                    x: SIDE + 22 + index as i32 * 104,
                    y: TOP + 94,
                    w: 96,
                    h: 30,
                }),
            )
            .expect("preset");
        let _ = tags;
    }

    window
        .add_fixed(
            ControlId(131),
            Kind::CheckList,
            "",
            Place::At(Rect {
                x: SIDE + 22,
                y: TOP + 138,
                w: 516,
                h: 310,
            }),
        )
        .expect("language list");
    refresh_language_list(window, builder);

    card(window, SIDE + 584, TOP, 308, 470);
    heading(
        window,
        102,
        &builder.loc("已选语言", "Selected", "選択済み"),
        SIDE + 606,
        TOP + 20,
    );
    label(
        window,
        103,
        &builder.loc(
            "第一项是 Office 界面语言",
            "The first one is the Office UI language",
            "先頭が Office の UI 言語です",
        ),
        Role::Small,
        SIDE + 606,
        TOP + 50,
        264,
        20,
    );
    window
        .add_fixed(
            ControlId(132),
            Kind::ListBox,
            "",
            Place::At(Rect {
                x: SIDE + 606,
                y: TOP + 76,
                w: 264,
                h: 296,
            }),
        )
        .expect("selected list");
    refresh_selected_list(window, builder);
    let up = builder.loc("上移", "Up", "上へ");
    let down = builder.loc("下移", "Down", "下へ");
    let remove = builder.loc("移除", "Remove", "削除");
    for (index, text) in [up, down, remove].iter().enumerate() {
        let id = ControlId(133 + index as u16);
        window
            .add_fixed(
                id,
                Kind::Button,
                text,
                Place::At(Rect {
                    x: SIDE + 606 + index as i32 * 92,
                    y: TOP + 384,
                    w: 84,
                    h: 32,
                }),
            )
            .expect("language action");
    }
    label(
        window,
        104,
        &builder.loc(
            "调整顺序即可改变主语言。",
            "Reorder to change the primary language.",
            "並べ替えると主言語が変わります。",
        ),
        Role::Small,
        SIDE + 606,
        TOP + 426,
        264,
        20,
    );
}

static LIST_SUPPRESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn refresh_language_list(window: &mut Window, builder: &Builder) {
    LIST_SUPPRESS.store(true, std::sync::atomic::Ordering::SeqCst);
    let items: Vec<String> = builder
        .filtered
        .iter()
        .map(|tag| format!("{}   ·   {tag}", builder.language_name(tag)))
        .collect();
    let list = window.control(ControlId(131));
    list.set_list_items(&items);
    for (index, tag) in builder.filtered.iter().enumerate() {
        list.set_list_checked(index, builder.languages.iter().any(|l| l == tag));
    }
    LIST_SUPPRESS.store(false, std::sync::atomic::Ordering::SeqCst);
}

fn refresh_selected_list(window: &mut Window, builder: &Builder) {
    let items: Vec<String> = builder
        .languages
        .iter()
        .enumerate()
        .map(|(index, tag)| format!("{}. {} ({tag})", index + 1, builder.language_name(tag)))
        .collect();
    window
        .control(ControlId(132))
        .set_list_box(&items, if items.is_empty() { None } else { Some(0) });
}

fn render_output(window: &mut Window, builder: &Builder) {
    card(window, SIDE, TOP, INNER, 300);
    heading(
        window,
        101,
        &builder.loc("输出", "Output", "出力"),
        SIDE + 22,
        TOP + 20,
    );
    label(
        window,
        102,
        &builder.loc("卷标", "Volume label", "ボリューム ラベル"),
        Role::Muted,
        SIDE + 24,
        TOP + 56,
        200,
        20,
    );
    window
        .add_fixed(
            ControlId(150),
            Kind::SingleLine,
            &builder.volume_label,
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 80,
                w: 300,
                h: 30,
            }),
        )
        .expect("volume");
    label(
        window,
        103,
        &builder.loc("1–11 个字符", "1–11 characters", "1〜11 文字"),
        Role::Small,
        SIDE + 338,
        TOP + 86,
        200,
        20,
    );

    label(
        window,
        104,
        &builder.loc("输出目录", "Output folder", "出力フォルダー"),
        Role::Muted,
        SIDE + 24,
        TOP + 124,
        200,
        20,
    );
    window
        .add_fixed(
            ControlId(151),
            Kind::SingleLine,
            &builder.output_dir,
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 148,
                w: 700,
                h: 30,
            }),
        )
        .expect("output dir");
    let browse = builder.loc("浏览…", "Browse…", "参照…");
    window
        .add_fixed(
            ControlId(152),
            Kind::Button,
            &browse,
            Place::At(Rect {
                x: SIDE + 736,
                y: TOP + 146,
                w: 112,
                h: BUTTON_H,
            }),
        )
        .expect("output browse");

    label(
        window,
        105,
        &builder.loc("文件名", "File name", "ファイル名"),
        Role::Muted,
        SIDE + 24,
        TOP + 192,
        200,
        20,
    );
    window
        .add_fixed(
            ControlId(153),
            Kind::SingleLine,
            &builder.output_name,
            Place::At(Rect {
                x: SIDE + 24,
                y: TOP + 216,
                w: 700,
                h: 30,
            }),
        )
        .expect("output name");
    label(
        window,
        106,
        &builder.loc(
            "留空则按版本、架构、语言数与 build 自动命名。",
            "Leave empty to name it after version, architectures, language count and build.",
            "空欄の場合はバージョン・アーキテクチャ・言語数・ビルドから自動命名します。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 254,
        760,
        20,
    );

    card(window, SIDE, TOP + 316, INNER, 154);
    heading(
        window,
        107,
        &builder.loc("最终文件名", "Final file name", "最終ファイル名"),
        SIDE + 22,
        TOP + 336,
    );
    label(
        window,
        108,
        &builder.resolved_name(),
        Role::Mono,
        SIDE + 22,
        TOP + 370,
        INNER - 44,
        26,
    );
    label(
        window,
        109,
        &builder.loc(
            "同时会生成同名的 .sha256 校验文件。",
            "A matching .sha256 file is written next to it.",
            "同名の .sha256 チェックサムも生成されます。",
        ),
        Role::Small,
        SIDE + 22,
        TOP + 404,
        INNER - 44,
        20,
    );
}

fn render_summary(window: &mut Window, builder: &Builder) {
    card(window, SIDE, TOP, INNER, 470);
    heading(
        window,
        101,
        &builder.loc("确认", "Review", "確認"),
        SIDE + 22,
        TOP + 20,
    );
    let products: Vec<String> = builder
        .products
        .iter()
        .map(|p| builder.product_name(p))
        .collect();
    let archs: Vec<&str> = builder.architectures.iter().map(|a| a.id()).collect();
    let build = if builder.build.trim().is_empty() {
        builder.loc("最新", "latest", "最新")
    } else {
        builder.build.clone()
    };
    let languages = if builder.languages.is_empty() {
        "-".to_string()
    } else {
        format!(
            "{} · {}",
            builder.languages.len(),
            builder
                .languages
                .iter()
                .map(|tag| builder.language_name(tag))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let rows = [
        (
            builder.loc("版本", "Version", "バージョン"),
            format!("LTSC {}", builder.ltsc_year),
        ),
        (builder.loc("Build", "Build", "ビルド"), build),
        (
            builder.loc("架构", "Architectures", "アーキテクチャ"),
            archs.join(", "),
        ),
        (
            builder.loc("产品", "Products", "製品"),
            if products.is_empty() {
                "-".to_string()
            } else {
                products.join(" / ")
            },
        ),
        (builder.loc("语言", "Languages", "言語"), languages),
        (
            builder.loc("卷标", "Volume label", "ボリューム ラベル"),
            builder.volume_label.clone(),
        ),
        (
            builder.loc("输出", "Output", "出力"),
            builder.output_dir.clone(),
        ),
        (
            builder.loc("估算体积", "Estimated size", "推定サイズ"),
            builder.estimate(),
        ),
    ];
    for (index, (key, value)) in rows.iter().enumerate() {
        let y = TOP + 64 + index as i32 * 44;
        label(
            window,
            110 + index as u16,
            key,
            Role::Muted,
            SIDE + 24,
            y,
            150,
            22,
        );
        label(
            window,
            130 + index as u16,
            value,
            Role::Body,
            SIDE + 190,
            y,
            660,
            24,
        );
    }
    label(
        window,
        150,
        &builder.loc(
            "开始后会依次获取 ODT、下载所选架构、暂存、生成清单、写入 ISO 并计算校验值。",
            "The build fetches the ODT, downloads each architecture, stages, writes the manifest, builds the ISO and hashes it.",
            "ODT 取得、各アーキテクチャのダウンロード、ステージング、マニフェスト、ISO 作成、ハッシュ計算を順に実行します。",
        ),
        Role::Small,
        SIDE + 24,
        TOP + 424,
        INNER - 48,
        24,
    );
}

fn render_progress(window: &mut Window, builder: &Builder) {
    let steps = [
        builder.loc("获取 ODT", "Fetch ODT", "ODT を取得"),
        builder.loc("解析 build", "Resolve build", "ビルドを解決"),
        builder.loc(
            "下载安装文件",
            "Download payload",
            "ペイロードをダウンロード",
        ),
        builder.loc("暂存文件", "Stage files", "ファイルをステージング"),
        builder.loc("生成清单", "Write manifest", "マニフェストを生成"),
        builder.loc("写入 ISO", "Write ISO", "ISO を書き込み"),
        builder.loc("计算 SHA-256", "Hash the ISO", "SHA-256 を計算"),
    ];
    card(window, SIDE, TOP, INNER, 300);
    heading(
        window,
        101,
        &builder.loc("步骤", "Steps", "ステップ"),
        SIDE + 22,
        TOP + 20,
    );
    for (index, text) in steps.iter().enumerate() {
        let done = builder.progress_done.get(index).copied().unwrap_or(false);
        let active = builder.progress_step == index && !done && !builder.progress_failed;
        let failed = builder.progress_failed && builder.progress_step == index;
        let (icon, role) = if failed {
            ("✕", Role::Danger)
        } else if done {
            ("✓", Role::Success)
        } else if active {
            ("●", Role::Link)
        } else {
            ("○", Role::Muted)
        };
        let y = TOP + 56 + index as i32 * 28;
        label(window, 170 + index as u16, icon, role, SIDE + 24, y, 22, 22);
        label(
            window,
            180 + index as u16,
            text,
            if active { Role::Body } else { Role::Muted },
            SIDE + 52,
            y,
            700,
            22,
        );
    }
    window
        .add_fixed(
            ControlId(160),
            Kind::Progress,
            "",
            Place::At(Rect {
                x: SIDE + 22,
                y: TOP + 266,
                w: INNER - 44,
                h: 12,
            }),
        )
        .expect("progress");
    window.set_progress(
        ControlId(160),
        builder.progress_fraction.map(|f| (f * 100.0) as u32),
    );

    card(window, SIDE, TOP + 316, INNER, 154);
    window
        .add_fixed(
            ControlId(161),
            Kind::ReadOnly,
            &builder.progress_log.join("\r\n"),
            Place::At(Rect {
                x: SIDE + 22,
                y: TOP + 334,
                w: INNER - 44,
                h: 120,
            }),
        )
        .expect("log");
    window.set_role(ControlId(161), Role::Mono);
}

fn render_done(window: &mut Window, builder: &Builder) {
    let Some(done) = &builder.done else {
        return;
    };
    card(window, SIDE, TOP, INNER, 380);
    let (icon, role) = if done.ok {
        ("✓", Role::Success)
    } else {
        ("✕", Role::Danger)
    };
    label(window, 190, icon, role, SIDE + 22, TOP + 30, 40, 30);
    label(
        window,
        191,
        &done.headline,
        Role::Heading,
        SIDE + 70,
        TOP + 30,
        760,
        30,
    );
    if done.ok {
        label(
            window,
            192,
            &builder.loc("ISO 文件", "ISO file", "ISO ファイル"),
            Role::Muted,
            SIDE + 24,
            TOP + 92,
            120,
            20,
        );
        label(
            window,
            193,
            &done.path,
            Role::Mono,
            SIDE + 24,
            TOP + 116,
            800,
            24,
        );
        label(
            window,
            194,
            &builder.loc("大小", "Size", "サイズ"),
            Role::Muted,
            SIDE + 24,
            TOP + 154,
            120,
            20,
        );
        label(
            window,
            195,
            &done.size,
            Role::Body,
            SIDE + 120,
            TOP + 154,
            300,
            20,
        );
        label(
            window,
            196,
            "SHA-256",
            Role::Muted,
            SIDE + 24,
            TOP + 192,
            120,
            20,
        );
        window
            .add_fixed(
                ControlId(197),
                Kind::ReadOnlyLine,
                &done.hash,
                Place::At(Rect {
                    x: SIDE + 24,
                    y: TOP + 214,
                    w: 844,
                    h: 30,
                }),
            )
            .expect("hash");
        window.set_role(ControlId(197), Role::Mono);

        let open = builder.loc("打开文件夹", "Open folder", "フォルダーを開く");
        let copy = builder.loc("复制校验值", "Copy hash", "ハッシュをコピー");
        let again = builder.loc("再制作一个", "Build another", "もう 1 つ作成");
        for (index, text) in [open, copy, again].iter().enumerate() {
            let id = ControlId(200 + index as u16);
            window
                .add_fixed(
                    id,
                    Kind::Button,
                    text,
                    Place::At(Rect {
                        x: SIDE + 24 + index as i32 * 152,
                        y: TOP + 280,
                        w: 140,
                        h: BUTTON_H,
                    }),
                )
                .expect("done action");
        }
    } else {
        label(
            window,
            198,
            &done.path,
            Role::Muted,
            SIDE + 24,
            TOP + 96,
            844,
            80,
        );
        label(
            window,
            199,
            &builder.loc(
                "详细原因见上方步骤与日志。可以返回修正设置后重试。",
                "See the steps and log above. Go back, adjust, and retry.",
                "上のステップとログを確認してください。戻って設定を修正し、再試行できます。",
            ),
            Role::Small,
            SIDE + 24,
            TOP + 190,
            844,
            40,
        );
    }
}

// ---------------------------------------------------------------------------
// Commands and state harvesting
// ---------------------------------------------------------------------------

fn on_command(window: &mut Window, id: ControlId, code: u16) {
    let builder = builder_slot();
    match id {
        ID_BACK => {
            harvest(window, builder);
            builder.page = match builder.page {
                Page::Version => Page::Welcome,
                Page::Products => Page::Version,
                Page::Languages => Page::Products,
                Page::Output => Page::Languages,
                Page::Summary => Page::Output,
                Page::Done => Page::Summary,
                other => other,
            };
            render(window, builder);
        }
        ID_ABOUT => open_about(window, builder),
        ID_UPDATE => crate::update_ui::open(builder.language),
        ID_CANCEL => {
            builder.cancel.cancel();
            window.set_enabled(ID_CANCEL, false);
            builder
                .progress_log
                .push(builder.loc("正在取消…", "Cancelling…", "キャンセル中…"));
            if builder.page == Page::Progress {
                render(window, builder);
            }
        }
        ID_NEXT => {
            harvest(window, builder);
            if builder.page == Page::Done {
                std::process::exit(0);
            }
            if let Some(message) = validate(builder) {
                officeiso_winui::show_error_dialog("OfficeIsoBuilder", &message);
                return;
            }
            if builder.page == Page::Summary {
                start_build(window, builder);
                return;
            }
            builder.page = match builder.page {
                Page::Welcome => Page::Version,
                Page::Version => Page::Products,
                Page::Products => Page::Languages,
                Page::Languages => Page::Output,
                Page::Output => Page::Summary,
                other => other,
            };
            render(window, builder);
        }
        ControlId(21) => {
            if let Some(folder) = window.pick_folder(&builder.loc(
                "选择缓存目录",
                "Choose the cache folder",
                "キャッシュ フォルダーを選択",
            )) {
                builder.cache_dir = folder.to_string_lossy().to_string();
                builder.clear_message = None;
                render(window, builder);
            }
        }
        ControlId(20) if code == 0x0300 => {
            if let Some(text) = window.text_if_present(ControlId(20)) {
                builder.cache_dir = text;
                builder.clear_message = None;
            }
        }
        ID_CLEAR_CACHE => {
            if let Some(text) = window.text_if_present(ControlId(20)) {
                builder.cache_dir = text;
            }
            let root = builder.cache_path();
            let message = match clear_cache_dir(&root) {
                Ok(0) => builder.loc(
                    "没有可清理的缓存。",
                    "No cache to clear.",
                    "削除するキャッシュはありません。",
                ),
                Ok(freed) => {
                    let size = human_gb(freed);
                    builder.loc(
                        &format!("已清理缓存（{size}）。"),
                        &format!("Cache cleared ({size})."),
                        &format!("キャッシュを削除しました（{size}）。"),
                    )
                }
                Err(error) => builder.loc(
                    &format!("清理缓存失败：{error}"),
                    &format!("Clear cache failed: {error}"),
                    &format!("キャッシュの削除に失敗しました：{error}"),
                ),
            };
            builder.clear_message = Some(message);
            render(window, builder);
        }
        ControlId(120) if builder.page == Page::Version && code == 1 => {
            // CBN_SELCHANGE: index 0 means "latest".
            if let Some(index) = window.control(ControlId(120)).selected_index() {
                builder.build = if index == 0 {
                    String::new()
                } else {
                    builder
                        .builds
                        .get(index - 1)
                        .map(|info| info.version.clone())
                        .unwrap_or_default()
                };
            }
        }
        ControlId(122) | ControlId(123) => {
            builder.architectures.clear();
            if window.is_checked(ControlId(122)) {
                builder.architectures.push(Architecture::X64);
            }
            if window.is_checked(ControlId(123)) {
                builder.architectures.push(Architecture::X86);
            }
        }
        ControlId(130) if code == 0x0300 && builder.page == Page::Languages => {
            if let Some(text) = window.text_if_present(ControlId(130)) {
                builder.language_filter = text;
            }
            builder.refresh_filter();
            refresh_language_list(window, builder);
        }
        ControlId(131) if builder.page == Page::Languages => {
            // LVN_ITEMCHANGED (-101) arrives as 0xFF9B; ignore the events
            // fired while the list is being repopulated.
            if !LIST_SUPPRESS.load(std::sync::atomic::Ordering::SeqCst) {
                harvest_languages(window, builder);
                refresh_selected_list(window, builder);
            }
        }
        ControlId(133) | ControlId(134) | ControlId(135) => {
            let selected = window
                .control(ControlId(132))
                .list_box_selection()
                .unwrap_or(0);
            let len = builder.languages.len();
            if len > 0 && selected < len {
                match id {
                    ControlId(133) if selected > 0 => {
                        builder.languages.swap(selected, selected - 1)
                    }
                    ControlId(134) if selected + 1 < len => {
                        builder.languages.swap(selected, selected + 1)
                    }
                    ControlId(135) => {
                        builder.languages.remove(selected);
                    }
                    _ => {}
                }
                render(window, builder);
            }
        }
        ControlId(140..=144) => {
            const PRESETS: [&[&str]; 5] = [
                &["zh-cn"],
                &["zh-tw"],
                &["en-us"],
                &["ja-jp"],
                &["zh-cn", "en-us", "ja-jp"],
            ];
            let index = (id.0 - 140) as usize;
            builder.languages = PRESETS[index].iter().map(|s| s.to_string()).collect();
            render(window, builder);
        }
        ControlId(152) => {
            if let Some(folder) = window.pick_folder(&builder.loc(
                "选择输出目录",
                "Choose the output folder",
                "出力フォルダーを選択",
            )) {
                builder.output_dir = folder.to_string_lossy().to_string();
                render(window, builder);
            }
        }
        ControlId(150) | ControlId(151) | ControlId(153) if code == 0x0300 => {
            if let Some(text) = window.text_if_present(ControlId(150)) {
                builder.volume_label = text;
            }
            if let Some(text) = window.text_if_present(ControlId(151)) {
                builder.output_dir = text;
            }
            if let Some(text) = window.text_if_present(ControlId(153)) {
                builder.output_name = text;
            }
        }
        ControlId(200) if builder.page == Page::Done => {
            if let Some(done) = &builder.done {
                let folder = std::path::Path::new(&done.path)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| done.path.clone());
                let _ = officeiso_winui::open_external(&folder);
            }
        }
        ControlId(201) if builder.page == Page::Done => {
            if let Some(done) = &builder.done {
                window.copy_to_clipboard(&done.hash);
            }
        }
        ControlId(202) if builder.page == Page::Done => {
            builder.page = Page::Welcome;
            builder.done = None;
            builder.progress_step = 0;
            builder.progress_done = vec![false; crate::pipeline::STEP_COUNT];
            builder.progress_failed = false;
            builder.progress_fraction = None;
            builder.progress_log.clear();
            builder.cancel = crate::pipeline::Cancel::new();
            render(window, builder);
        }
        _ => {}
    }
}

fn harvest(window: &Window, builder: &mut Builder) {
    match builder.page {
        Page::Version => {
            for (index, version) in catalog::VERSIONS.iter().enumerate() {
                if window.is_checked(ControlId(110 + index as u16))
                    && builder.ltsc_year != version.year
                {
                    builder.ltsc_year = version.year;
                    builder.products = catalog::products_for_year(version.year)
                        .iter()
                        .filter(|p| p.default_selected)
                        .map(|p| p.id.to_string())
                        .collect();
                    builder.default_products = builder.products.clone();
                    builder.volume_label = format!("OLTSC{}", version.year);
                    builder.builds.clear();
                    builder.builds_for = None;
                    builder.build = String::new();
                }
            }
            builder.architectures.clear();
            if window.is_checked(ControlId(122)) {
                builder.architectures.push(Architecture::X64);
            }
            if window.is_checked(ControlId(123)) {
                builder.architectures.push(Architecture::X86);
            }
            if let Some(index) = window.control(ControlId(120)).selected_index() {
                builder.build = if index == 0 {
                    String::new()
                } else {
                    builder
                        .builds
                        .get(index - 1)
                        .map(|info| info.version.clone())
                        .unwrap_or_default()
                };
            }
        }
        Page::Products => {
            let catalog = catalog::products_for_year(builder.ltsc_year);
            builder.products.clear();
            builder.default_products.clear();
            for (index, product) in catalog.iter().enumerate() {
                let include = ControlId(120 + index as u16);
                if window.is_checked(include) {
                    builder.products.push(product.id.to_string());
                    if window.is_checked(ControlId(130 + index as u16)) {
                        builder.default_products.push(product.id.to_string());
                    }
                }
            }
        }
        Page::Languages => harvest_languages(window, builder),
        Page::Output => {
            builder.volume_label = window.text_of(ControlId(150)).trim().to_string();
            builder.output_dir = window.text_of(ControlId(151)).trim().to_string();
            builder.output_name = window.text_of(ControlId(153)).trim().to_string();
        }
        _ => {}
    }
}

fn harvest_languages(window: &Window, builder: &mut Builder) {
    let list = window.control(ControlId(131));
    let count = list.list_len().min(builder.filtered.len());
    let mut checked: Vec<String> = Vec::new();
    for index in 0..count {
        if list.is_list_checked(index)
            && let Some(tag) = builder.filtered.get(index)
        {
            checked.push(tag.clone());
        }
    }
    // Preserve the previous order for tags that stayed selected, then append
    // the newly checked ones in list order.
    let mut next: Vec<String> = builder
        .languages
        .iter()
        .filter(|tag| checked.contains(tag))
        .cloned()
        .collect();
    for tag in checked {
        if !next.contains(&tag) {
            next.push(tag);
        }
    }
    builder.languages = next;
}

fn validate(builder: &Builder) -> Option<String> {
    match builder.page {
        Page::Version => {
            if builder.architectures.is_empty() {
                return Some(builder.loc(
                    "至少选择一种架构。",
                    "Pick at least one architecture.",
                    "アーキテクチャを 1 つ以上選択してください。",
                ));
            }
        }
        Page::Products => {
            if builder.products.is_empty() {
                return Some(builder.loc(
                    "至少选择一个产品。",
                    "Pick at least one product.",
                    "製品を 1 つ以上選択してください。",
                ));
            }
        }
        Page::Languages => {
            if builder.languages.is_empty() {
                return Some(builder.loc(
                    "至少选择一种语言。",
                    "Pick at least one language.",
                    "言語を 1 つ以上選択してください。",
                ));
            }
        }
        Page::Output => {
            if builder.volume_label.is_empty() || builder.volume_label.len() > 11 {
                return Some(builder.loc(
                    "卷标为 1 到 11 个字符。",
                    "The volume label is 1-11 characters.",
                    "ボリューム ラベルは 1〜11 文字です。",
                ));
            }
            if builder.output_dir.is_empty() {
                return Some(builder.loc(
                    "请填写输出目录。",
                    "Set an output folder.",
                    "出力フォルダーを指定してください。",
                ));
            }
        }
        _ => {}
    }
    None
}

// ---------------------------------------------------------------------------
// Build execution
// ---------------------------------------------------------------------------

fn start_build(window: &mut Window, builder: &mut Builder) {
    builder.page = Page::Progress;
    builder.progress_step = 0;
    builder.progress_done = vec![false; crate::pipeline::STEP_COUNT];
    builder.progress_failed = false;
    builder.progress_fraction = None;
    builder.progress_log.clear();
    builder.cancel = crate::pipeline::Cancel::new();
    render(window, builder);

    let input = builder.pipeline_input();
    let cancel = builder.cancel.clone();
    window.spawn_task(1, move |emit| {
        let mut last_step = 0usize;
        let mut report = |event: crate::pipeline::Event| -> Result<(), crate::pipeline::Failure> {
            match event {
                crate::pipeline::Event::Step { index, text } => {
                    last_step = index;
                    emit(officeiso_winui::TaskEvent::Stage {
                        index,
                        fraction: None,
                    });
                    emit(officeiso_winui::TaskEvent::Line(text));
                }
                crate::pipeline::Event::Detail(text) => {
                    emit(officeiso_winui::TaskEvent::Line(text));
                }
                crate::pipeline::Event::Fraction(value) => {
                    emit(officeiso_winui::TaskEvent::Stage {
                        index: last_step,
                        fraction: Some(value),
                    });
                }
            }
            Ok(())
        };
        match crate::pipeline::run(&input, &cancel, &mut report) {
            Ok(outcome) => {
                emit(officeiso_winui::TaskEvent::Payload(format!(
                    "{}\n{}\n{}",
                    outcome.iso_path.display(),
                    outcome.bytes,
                    outcome.sha256
                )));
                emit(officeiso_winui::TaskEvent::Done(Ok(0)));
            }
            Err(error) => {
                emit(officeiso_winui::TaskEvent::Line(format!("失败: {error}")));
                emit(officeiso_winui::TaskEvent::Done(Err(error.to_string())));
            }
        }
    });
}

fn on_task(window: &mut Window, _task: u32, event: officeiso_winui::TaskEvent) {
    let builder = builder_slot();
    match event {
        officeiso_winui::TaskEvent::Stage { index, fraction } => {
            if index < builder.progress_done.len() {
                for slot in builder.progress_done.iter_mut().take(index) {
                    *slot = true;
                }
                builder.progress_step = index;
            }
            builder.progress_fraction = fraction;
            if builder.page == Page::Progress {
                render(window, builder);
            }
        }
        officeiso_winui::TaskEvent::Line(line) => {
            builder.progress_log.push(line);
            if builder.progress_log.len() > 200 {
                builder.progress_log.remove(0);
            }
            if builder.page == Page::Progress {
                render(window, builder);
            }
        }
        officeiso_winui::TaskEvent::Info(text) => {
            if let Some(version) = text.strip_prefix("update:") {
                if crate::update::is_newer(version, crate::update::CURRENT_VERSION) {
                    builder.latest_version = Some(version.to_string());
                    let label = builder.update_button_label();
                    window.set_text(ID_UPDATE, &label);
                }
                return;
            }
            builder.net = if text == "net:ok" {
                NetStatus::Ok
            } else {
                NetStatus::Fail
            };
            if builder.page == Page::Welcome {
                render(window, builder);
            }
        }
        officeiso_winui::TaskEvent::Payload(payload) => {
            let mut parts = payload.split('\n');
            let path = parts.next().unwrap_or_default().to_string();
            let bytes = parts
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);
            let hash = parts.next().unwrap_or_default().to_string();
            builder.done = Some(DoneInfo {
                ok: true,
                headline: builder.loc("制作完成", "Build finished", "作成完了"),
                path,
                size: human_gb(bytes),
                hash,
            });
        }
        officeiso_winui::TaskEvent::Done(result) => {
            if builder.progress_done.len() > builder.progress_step {
                builder.progress_done[builder.progress_step] = result.is_ok();
            }
            if result.is_err() {
                builder.progress_failed = true;
                let message = result.err().unwrap_or_default();
                builder.done = Some(DoneInfo {
                    ok: false,
                    headline: builder.loc("制作失败", "Build failed", "作成に失敗"),
                    path: message,
                    size: String::new(),
                    hash: String::new(),
                });
            }
            builder.page = Page::Done;
            render(window, builder);
        }
        _ => {}
    }
}

fn probe_network(window: &Window) {
    window.spawn_task(9, |emit| {
        use std::net::{TcpStream, ToSocketAddrs};
        let ok = ("officecdn.microsoft.com", 443u16)
            .to_socket_addrs()
            .ok()
            .and_then(|mut addrs| addrs.next())
            .map(|addr| {
                TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(3)).is_ok()
            })
            .unwrap_or(false);
        emit(officeiso_winui::TaskEvent::Info(if ok {
            "net:ok".into()
        } else {
            "net:fail".into()
        }));
    });
}

/// Start-up check for a newer GitHub release; the footer button label
/// picks up the result through a `TaskEvent::Info("update:<version>")`.
fn probe_update(window: &Window) {
    window.spawn_task(8, |emit| {
        if let Ok(release) = crate::update::check_latest() {
            emit(officeiso_winui::TaskEvent::Info(format!(
                "update:{}",
                release.version
            )));
        }
    });
}

/// Builds of one channel from the release API (cached per year, 4 s cap).
fn load_builds(year: u16) -> Vec<BuildInfo> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<u16, Vec<BuildInfo>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().expect("build cache").get(&year) {
        return hit.clone();
    }
    let channel = catalog::version_by_year(year)
        .map(|v| v.channel)
        .unwrap_or("PerpetualVL2024");
    let releases = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(2))
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .ok()
        .and_then(|client| {
            client
                .get(officeiso_core::release::ENDPOINT)
                .header(reqwest::header::USER_AGENT, "OfficeIsoBuilder")
                .send()
                .ok()
        })
        .and_then(|response| response.text().ok())
        .and_then(|text| officeiso_core::release::parse_releases(&text, channel).ok())
        .unwrap_or_default();
    let builds: Vec<BuildInfo> = releases
        .into_iter()
        .map(|release| BuildInfo {
            version: release.version,
            date: release
                .availability_date
                .split('T')
                .next()
                .unwrap_or_default()
                .to_string(),
        })
        .collect();
    cache
        .lock()
        .expect("build cache")
        .insert(year, builds.clone());
    builds
}

// ---------------------------------------------------------------------------
// About window
// ---------------------------------------------------------------------------

fn open_about(_window: &mut Window, builder: &Builder) {
    let title = builder.loc("关于", "About", "バージョン情報");
    let mut about = match Window::new(&title, 480, 470, builder.language) {
        Ok(window) => window,
        Err(_) => return,
    };
    about.set_chrome(Chrome {
        title: "OfficeIsoBuilder".into(),
        subtitle: builder.loc(
            "Office LTSC 离线安装 ISO 制作工具",
            "Offline ISO builder for Office LTSC",
            "Office LTSC オフライン ISO 作成ツール",
        ),
        steps: Vec::new(),
        active: None,
    });
    about.add_card(Rect {
        x: 24,
        y: 156,
        w: 432,
        h: 230,
    });
    let qr_path = cache_root().join("about-qr.jpg");
    if !qr_path.is_file() {
        let _ = std::fs::write(&qr_path, crate::QR_JPG);
    }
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
    about
        .add_label(
            ControlId(2),
            &format!("OfficeIsoBuilder {}", env!("CARGO_PKG_VERSION")),
            Role::Heading,
            Place::At(Rect {
                x: 158,
                y: 182,
                w: 280,
                h: 26,
            }),
        )
        .expect("version");
    about
        .add_label(
            ControlId(3),
            "GPL-3.0",
            Role::Muted,
            Place::At(Rect {
                x: 158,
                y: 212,
                w: 280,
                h: 20,
            }),
        )
        .expect("license");
    about
        .add_label(
            ControlId(4),
            officeiso_winui::PROJECT_URL,
            Role::Link,
            Place::At(Rect {
                x: 46,
                y: 292,
                w: 388,
                h: 22,
            }),
        )
        .expect("url");
    about
        .add_label(
            ControlId(5),
            &builder.loc(
                "制作端会把安装端、ODT、安装文件与清单打包为 UDF ISO。",
                "The builder packs the installer, ODT, payload and manifest into a UDF ISO.",
                "インストーラー、ODT、ペイロード、マニフェストを UDF ISO にまとめます。",
            ),
            Role::Small,
            Place::At(Rect {
                x: 46,
                y: 320,
                w: 388,
                h: 40,
            }),
        )
        .expect("note");
    about
        .add_fixed(
            ControlId(6),
            Kind::Button,
            &builder.loc("打开项目页面", "Open project page", "プロジェクトを開く"),
            Place::At(Rect {
                x: 46,
                y: 406,
                w: 150,
                h: BUTTON_H,
            }),
        )
        .expect("open");
    about.set_primary(ControlId(6), true);
    about
        .add_fixed(
            ControlId(8),
            Kind::Button,
            &builder.loc("检查更新", "Check updates", "更新を確認"),
            Place::At(Rect {
                x: 206,
                y: 406,
                w: 140,
                h: BUTTON_H,
            }),
        )
        .expect("update");
    about
        .add_fixed(
            ControlId(7),
            Kind::Button,
            &builder.loc("关闭", "Close", "閉じる"),
            Place::At(Rect {
                x: 356,
                y: 406,
                w: 100,
                h: BUTTON_H,
            }),
        )
        .expect("close");
    let language = builder.language;
    about.set_on_command(Box::new(move |window, id, _code| match id {
        ControlId(6) => {
            let _ = officeiso_winui::open_external(officeiso_winui::PROJECT_URL);
        }
        ControlId(7) => window.close(),
        ControlId(8) => crate::update_ui::open(language),
        _ => {}
    }));
    about.relayout();
    about.show();
}

#[cfg(test)]
mod tests {
    use super::clear_cache_dir;

    #[test]
    fn clears_known_cache_subfolders_only() {
        let root =
            std::env::temp_dir().join(format!("officeiso-cache-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("cache").join("PerpetualVL2024")).unwrap();
        std::fs::write(
            root.join("cache").join("PerpetualVL2024").join("data.bin"),
            vec![0u8; 1024],
        )
        .unwrap();
        std::fs::create_dir_all(root.join("odt")).unwrap();
        std::fs::write(root.join("odt").join("setup.exe"), b"x").unwrap();
        std::fs::create_dir_all(root.join("staging").join("1")).unwrap();
        std::fs::write(root.join("staging").join("1").join("a"), b"yy").unwrap();
        std::fs::create_dir_all(root.join("logs")).unwrap();
        std::fs::write(root.join("logs").join("log.txt"), b"zzz").unwrap();
        std::fs::create_dir_all(root.join("keep")).unwrap();
        std::fs::write(root.join("keep").join("important.txt"), b"keep").unwrap();

        let freed = clear_cache_dir(&root).expect("clear");
        assert_eq!(freed, 1024 + 1 + 2 + 3);
        assert!(!root.join("cache").exists());
        assert!(!root.join("odt").exists());
        assert!(!root.join("staging").exists());
        assert!(!root.join("logs").exists());
        assert!(root.join("keep").join("important.txt").is_file());
        assert_eq!(clear_cache_dir(&root).expect("clear empty"), 0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
