//! Update window: checks GitHub for the newest release and downloads /
//! installs it. The window is independent of the wizard page state so it
//! can be opened from the footer or from the About window at any time.

use crate::update::{self, DownloadEvent, Downloaded, ReleaseInfo};
use officeiso_core::UiLanguage;
use officeiso_winui::{Chrome, ControlId, Kind, Place, Rect, Role, TaskEvent, Window};
use std::cell::RefCell;
use std::rc::Rc;

const UW: i32 = 620;
const UH: i32 = 560;
const TOP: i32 = 156;
const SIDE: i32 = 24;
const INNER: i32 = UW - 2 * SIDE;
const FOOTER_Y: i32 = UH - 76 + 21;
const BUTTON_H: i32 = 34;

const ID_CHECK: ControlId = ControlId(210);
const ID_RELEASES: ControlId = ControlId(211);
const ID_CLOSE: ControlId = ControlId(212);
const ID_PRIMARY: ControlId = ControlId(213);
const ID_ACCELERATE: ControlId = ControlId(201);
const ID_PROGRESS: ControlId = ControlId(202);
const ID_DOWNLOAD_STATUS: ControlId = ControlId(203);

#[derive(Clone)]
struct UpdateState {
    language: UiLanguage,
    current: String,
    checking: bool,
    release: Option<ReleaseInfo>,
    check_error: Option<String>,
    downloading: bool,
    progress: Option<u32>,
    download_note: Option<String>,
    download_error: Option<String>,
    downloaded: Option<Downloaded>,
    accelerated: bool,
}

impl UpdateState {
    fn new(language: UiLanguage) -> Self {
        Self {
            language,
            current: update::CURRENT_VERSION.to_string(),
            checking: false,
            release: None,
            check_error: None,
            downloading: false,
            progress: None,
            download_note: None,
            download_error: None,
            downloaded: None,
            accelerated: true,
        }
    }

    fn loc(&self, zh: &str, en: &str, ja: &str) -> String {
        officeiso_core::i18n::text(self.language, zh, en, ja)
    }

    fn has_update(&self) -> bool {
        self.release
            .as_ref()
            .map(|release| update::is_newer(&release.version, &self.current))
            .unwrap_or(false)
    }
}

/// Opens the update window and starts a background check.
pub fn open(language: UiLanguage) {
    let title = officeiso_core::i18n::text(language, "检查更新", "Check for updates", "更新を確認");
    let mut window = match Window::new(&title, UW, UH, language) {
        Ok(window) => window,
        Err(_) => return,
    };
    let state = Rc::new(RefCell::new(UpdateState::new(language)));
    redraw(&mut window, &state);
    let command_state = Rc::clone(&state);
    window.set_on_command(Box::new(move |window, id, code| {
        on_command(window, &command_state, id, code);
    }));
    let task_state = Rc::clone(&state);
    window.set_on_task(Box::new(move |window, task, event| {
        on_task(window, &task_state, task, event);
    }));
    window.show();
    start_check(&mut window, &state);
}

/// Re-renders from a snapshot so no `RefCell` borrow is held while the
/// window creates controls (creating/destroying controls can dispatch
/// notifications synchronously).
fn redraw(window: &mut Window, state: &Rc<RefCell<UpdateState>>) {
    let snapshot = state.borrow().clone();
    render(window, &snapshot);
}

fn render(window: &mut Window, state: &UpdateState) {
    window.reset_page();
    window.set_chrome(Chrome {
        title: state.loc("检查更新", "Check for updates", "更新を確認"),
        subtitle: state.loc(
            "从 GitHub 获取最新发布版本，可经 jscdn.msone.top 加速下载。",
            "Fetch the latest release from GitHub; downloads can use the jscdn.msone.top mirror.",
            "GitHub から最新リリースを取得します。jscdn.msone.top ミラーで高速化できます。",
        ),
        steps: Vec::new(),
        active: None,
    });

    // --- Versions card -----------------------------------------------------
    window.add_card(Rect {
        x: SIDE,
        y: TOP,
        w: INNER,
        h: 190,
    });
    heading(
        window,
        101,
        &state.loc("版本信息", "Versions", "バージョン情報"),
        SIDE + 22,
        TOP + 20,
    );
    label(
        window,
        102,
        &state.loc("当前版本", "Current version", "現在のバージョン"),
        Role::Muted,
        SIDE + 22,
        TOP + 58,
        160,
        22,
    );
    label(
        window,
        103,
        &state.current,
        Role::Body,
        SIDE + 190,
        TOP + 58,
        360,
        22,
    );
    label(
        window,
        104,
        &state.loc("最新版本", "Latest version", "最新バージョン"),
        Role::Muted,
        SIDE + 22,
        TOP + 90,
        160,
        22,
    );
    let latest = if state.checking {
        state.loc("检查中…", "checking…", "確認中…")
    } else {
        state
            .release
            .as_ref()
            .map(|release| release.version.clone())
            .unwrap_or_else(|| "—".to_string())
    };
    label(
        window,
        105,
        &latest,
        Role::Body,
        SIDE + 190,
        TOP + 90,
        360,
        22,
    );
    let (status_role, status_text) = check_status(state);
    label(
        window,
        106,
        &status_text,
        status_role,
        SIDE + 22,
        TOP + 132,
        INNER - 44,
        46,
    );

    // --- Download card -----------------------------------------------------
    window.add_card(Rect {
        x: SIDE,
        y: TOP + 204,
        w: INNER,
        h: 128,
    });
    window
        .add_fixed(
            ID_ACCELERATE,
            Kind::CheckBox,
            &state.loc(
                "使用 jscdn.msone.top 加速下载",
                "Accelerate downloads with jscdn.msone.top",
                "jscdn.msone.top でダウンロードを高速化",
            ),
            Place::At(Rect {
                x: SIDE + 22,
                y: TOP + 222,
                w: 460,
                h: 24,
            }),
        )
        .expect("accelerate");
    window.set_checked(ID_ACCELERATE, state.accelerated);
    window.set_enabled(
        ID_ACCELERATE,
        !state.downloading && state.downloaded.is_none(),
    );
    window
        .add_fixed(
            ID_PROGRESS,
            Kind::Progress,
            "",
            Place::At(Rect {
                x: SIDE + 22,
                y: TOP + 256,
                w: INNER - 44,
                h: 10,
            }),
        )
        .expect("progress");
    if state.downloading {
        window.set_progress(ID_PROGRESS, state.progress);
    } else if state.downloaded.is_some() {
        window.set_progress(ID_PROGRESS, Some(100));
    } else {
        window.set_progress(ID_PROGRESS, Some(0));
    }
    label(
        window,
        203,
        &download_status(state),
        download_role(state),
        SIDE + 22,
        TOP + 276,
        INNER - 44,
        46,
    );

    // --- Footer ------------------------------------------------------------
    window
        .add_fixed(
            ID_CHECK,
            Kind::Button,
            &state.loc("重新检查", "Check again", "再確認"),
            Place::At(Rect {
                x: SIDE,
                y: FOOTER_Y,
                w: 104,
                h: BUTTON_H,
            }),
        )
        .expect("check");
    window.set_enabled(ID_CHECK, !state.checking && !state.downloading);
    window
        .add_fixed(
            ID_RELEASES,
            Kind::Button,
            &state.loc("发布页面", "Releases", "リリース"),
            Place::At(Rect {
                x: SIDE + 114,
                y: FOOTER_Y,
                w: 104,
                h: BUTTON_H,
            }),
        )
        .expect("releases");

    let (primary_text, primary_enabled) = primary_action(state);
    window
        .add_fixed(
            ID_PRIMARY,
            Kind::Button,
            &primary_text,
            Place::At(Rect {
                x: UW - SIDE - 96 - 10 - 150,
                y: FOOTER_Y,
                w: 150,
                h: BUTTON_H,
            }),
        )
        .expect("primary");
    window.set_primary(ID_PRIMARY, true);
    window.set_enabled(ID_PRIMARY, primary_enabled);
    window
        .add_fixed(
            ID_CLOSE,
            Kind::Button,
            &state.loc("关闭", "Close", "閉じる"),
            Place::At(Rect {
                x: UW - SIDE - 96,
                y: FOOTER_Y,
                w: 96,
                h: BUTTON_H,
            }),
        )
        .expect("close");

    window.relayout();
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

#[allow(clippy::too_many_arguments)]
fn label(window: &mut Window, id: u16, text: &str, role: Role, x: i32, y: i32, w: i32, h: i32) {
    window
        .add_label(ControlId(id), text, role, Place::At(Rect { x, y, w, h }))
        .expect("label");
}

fn check_status(state: &UpdateState) -> (Role, String) {
    if state.checking {
        return (
            Role::Muted,
            state.loc(
                "正在检查 GitHub 上的最新发布…",
                "Checking the latest release on GitHub…",
                "GitHub の最新リリースを確認しています…",
            ),
        );
    }
    if let Some(error) = &state.check_error {
        return (
            Role::Danger,
            state.loc(
                &format!("检查失败：{error}"),
                &format!("Check failed: {error}"),
                &format!("確認に失敗しました：{error}"),
            ),
        );
    }
    if let Some(release) = &state.release {
        if state.has_update() {
            let date = release
                .published_at
                .split('T')
                .next()
                .filter(|value| !value.is_empty());
            let text = match date {
                Some(date) => state.loc(
                    &format!("发现新版本 {}（{date}）", release.version),
                    &format!("New version {} available ({date})", release.version),
                    &format!("新しいバージョン {} があります（{date}）", release.version),
                ),
                None => state.loc(
                    &format!("发现新版本 {}", release.version),
                    &format!("New version {} available", release.version),
                    &format!("新しいバージョン {} があります", release.version),
                ),
            };
            return (Role::Link, text);
        }
        return (
            Role::Success,
            state.loc(
                "已是最新版本。",
                "You are on the latest version.",
                "最新バージョンです。",
            ),
        );
    }
    (
        Role::Muted,
        state.loc("尚未检查。", "Not checked yet.", "まだ確認していません。"),
    )
}

fn download_status(state: &UpdateState) -> String {
    if state.downloading {
        if state.download_note.as_deref() == Some("verifying") {
            return state.loc(
                "正在校验 SHA-256…",
                "Verifying SHA-256…",
                "SHA-256 を検証中…",
            );
        }
        return match state.progress {
            Some(percent) => state.loc(
                &format!("正在下载… {percent}%"),
                &format!("Downloading… {percent}%"),
                &format!("ダウンロード中… {percent}%"),
            ),
            None => state.loc("正在下载…", "Downloading…", "ダウンロード中…"),
        };
    }
    if let Some(error) = &state.download_error {
        return state.loc(
            &format!("更新失败：{error}"),
            &format!("Update failed: {error}"),
            &format!("更新に失敗しました：{error}"),
        );
    }
    if let Some(downloaded) = &state.downloaded {
        if downloaded.verified {
            return state.loc(
                "下载完成，SHA-256 校验通过。点击“安装并重启”完成更新。",
                "Downloaded and SHA-256 verified. Click “Install and restart” to finish.",
                "ダウンロード完了、SHA-256 検証済み。「インストールして再起動」で更新します。",
            );
        }
        return state.loc(
            "下载完成（未取得校验文件）。点击“安装并重启”完成更新。",
            "Downloaded (checksum file unavailable). Click “Install and restart” to finish.",
            "ダウンロード完了（チェックサム未取得）。「インストールして再起動」で更新します。",
        );
    }
    state.loc(
        "将从发布页下载 OfficeIsoBuilder.exe。",
        "OfficeIsoBuilder.exe will be downloaded from the release.",
        "リリースから OfficeIsoBuilder.exe をダウンロードします。",
    )
}

fn download_role(state: &UpdateState) -> Role {
    if state.download_error.is_some() {
        Role::Danger
    } else if state.downloaded.is_some() && !state.downloading {
        if state
            .downloaded
            .as_ref()
            .map(|d| d.verified)
            .unwrap_or(false)
        {
            Role::Success
        } else {
            Role::Muted
        }
    } else {
        Role::Muted
    }
}

fn primary_action(state: &UpdateState) -> (String, bool) {
    if state.downloaded.is_some() && !state.downloading {
        return (
            state.loc("安装并重启", "Install & restart", "インストールして再起動"),
            true,
        );
    }
    let enabled = !state.checking && !state.downloading && state.has_update();
    (
        state.loc(
            "下载并安装",
            "Download & install",
            "ダウンロードしてインストール",
        ),
        enabled,
    )
}

fn start_check(window: &mut Window, state: &Rc<RefCell<UpdateState>>) {
    {
        let mut borrowed = state.borrow_mut();
        borrowed.checking = true;
        borrowed.release = None;
        borrowed.check_error = None;
        borrowed.download_error = None;
        borrowed.downloaded = None;
        borrowed.progress = None;
        borrowed.download_note = None;
    }
    redraw(window, state);
    window.spawn_task(1, |emit| match update::check_latest() {
        Ok(release) => {
            let sanitize = |text: &str| text.replace(['\r', '\n'], " ");
            emit(TaskEvent::Payload(format!(
                "{}\n{}\n{}\n{}\n{}\n{}",
                sanitize(&release.version),
                sanitize(&release.tag),
                sanitize(&release.name),
                sanitize(&release.html_url),
                sanitize(&release.published_at),
                if release.prerelease { "1" } else { "0" }
            )));
            emit(TaskEvent::Done(Ok(0)));
        }
        Err(error) => emit(TaskEvent::Done(Err(error))),
    });
}

fn start_download(window: &mut Window, state: &Rc<RefCell<UpdateState>>) {
    let release = {
        let mut borrowed = state.borrow_mut();
        let Some(release) = borrowed.release.clone() else {
            return;
        };
        borrowed.downloading = true;
        borrowed.progress = None;
        borrowed.download_note = None;
        borrowed.download_error = None;
        borrowed.downloaded = None;
        release
    };
    redraw(window, state);
    let accelerated = state.borrow().accelerated;
    let dest = update::updates_dir();
    window.spawn_task(2, move |emit| {
        let mut report = |event: DownloadEvent| match event {
            DownloadEvent::Progress(percent) => emit(TaskEvent::Progress(percent)),
            DownloadEvent::Stage(stage) => emit(TaskEvent::Info(format!("update:stage:{stage}"))),
        };
        match update::download_release(&release, accelerated, &dest, &mut report) {
            Ok(downloaded) => {
                emit(TaskEvent::Payload(format!(
                    "{}\n{}",
                    downloaded.path.display(),
                    if downloaded.verified { "1" } else { "0" }
                )));
                emit(TaskEvent::Done(Ok(0)));
            }
            Err(error) => emit(TaskEvent::Done(Err(error))),
        }
    });
}

fn on_command(window: &mut Window, state: &Rc<RefCell<UpdateState>>, id: ControlId, _code: u16) {
    match id {
        ID_CHECK => start_check(window, state),
        ID_ACCELERATE => {
            let checked = window.is_checked(ID_ACCELERATE);
            state.borrow_mut().accelerated = checked;
        }
        ID_RELEASES => {
            let url = state
                .borrow()
                .release
                .as_ref()
                .map(|release| release.html_url.clone())
                .filter(|url| !url.is_empty())
                .unwrap_or_else(|| update::RELEASES_PAGE.to_string());
            let _ = officeiso_winui::open_external(&url);
        }
        ID_CLOSE => window.close(),
        ID_PRIMARY => {
            let has_downloaded = state.borrow().downloaded.is_some();
            if has_downloaded {
                install_and_restart(window, state);
            } else {
                let can_download = {
                    let borrowed = state.borrow();
                    !borrowed.checking && !borrowed.downloading && borrowed.has_update()
                };
                if can_download {
                    start_download(window, state);
                }
            }
        }
        _ => {}
    }
}

fn install_and_restart(window: &mut Window, state: &Rc<RefCell<UpdateState>>) {
    let Some(downloaded) = state.borrow().downloaded.clone() else {
        return;
    };
    let target = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            state.borrow_mut().download_error = Some(format!("current exe: {error}"));
            redraw(window, state);
            return;
        }
    };
    match update::launch_apply(&downloaded.path, &target, &update::updates_dir()) {
        Ok(()) => {
            // The helper waits for this process to exit, replaces the exe
            // and starts the new version.
            std::process::exit(0);
        }
        Err(error) => {
            state.borrow_mut().download_error = Some(error);
            redraw(window, state);
        }
    }
}

fn on_task(window: &mut Window, state: &Rc<RefCell<UpdateState>>, task: u32, event: TaskEvent) {
    match task {
        1 => match event {
            TaskEvent::Payload(payload) => {
                let mut parts = payload.split('\n');
                let version = parts.next().unwrap_or_default().to_string();
                let tag = parts.next().unwrap_or_default().to_string();
                let name = parts.next().unwrap_or_default().to_string();
                let html_url = parts.next().unwrap_or_default().to_string();
                let published_at = parts.next().unwrap_or_default().to_string();
                let prerelease = parts.next().unwrap_or("0") == "1";
                state.borrow_mut().release = Some(ReleaseInfo {
                    tag,
                    version,
                    name,
                    html_url,
                    published_at,
                    prerelease,
                    assets: Vec::new(),
                });
            }
            TaskEvent::Done(result) => {
                {
                    let mut borrowed = state.borrow_mut();
                    borrowed.checking = false;
                    if let Err(error) = result {
                        borrowed.release = None;
                        borrowed.check_error = Some(error);
                    }
                }
                redraw(window, state);
            }
            _ => {}
        },
        2 => match event {
            TaskEvent::Progress(percent) => {
                let mut borrowed = state.borrow_mut();
                borrowed.downloading = true;
                borrowed.progress = Some(percent as u32);
                borrowed.download_note = None;
                window.set_progress(ID_PROGRESS, Some(percent as u32));
                let text = download_status(&borrowed);
                window.set_text(ID_DOWNLOAD_STATUS, &text);
                window.set_role(ID_DOWNLOAD_STATUS, Role::Muted);
            }
            TaskEvent::Info(text) if text == "update:stage:verifying" => {
                let mut borrowed = state.borrow_mut();
                borrowed.download_note = Some("verifying".into());
                let text = download_status(&borrowed);
                window.set_text(ID_DOWNLOAD_STATUS, &text);
            }
            TaskEvent::Info(text) if text == "update:stage:unverified" => {
                state.borrow_mut().download_note = Some("unverified".into());
            }
            TaskEvent::Payload(payload) => {
                let mut parts = payload.split('\n');
                let path = std::path::PathBuf::from(parts.next().unwrap_or_default());
                let verified = parts.next().unwrap_or("0") == "1";
                let mut borrowed = state.borrow_mut();
                borrowed.downloaded = Some(Downloaded { path, verified });
                borrowed.progress = Some(100);
            }
            TaskEvent::Done(result) => {
                {
                    let mut borrowed = state.borrow_mut();
                    borrowed.downloading = false;
                    borrowed.download_note = None;
                    match result {
                        Ok(_) => {
                            if borrowed.downloaded.is_none() {
                                borrowed.download_error =
                                    Some("download finished without a file".into());
                            }
                        }
                        Err(error) => {
                            borrowed.downloaded = None;
                            borrowed.progress = None;
                            borrowed.download_error = Some(error);
                        }
                    }
                }
                redraw(window, state);
            }
            _ => {}
        },
        _ => {}
    }
}

/// Called by the helper process when replacing the executable failed.
pub fn report_apply_failure(error: &str) {
    officeiso_winui::show_error_dialog(
        "OfficeIsoBuilder",
        &format!(
            "更新安装失败，请手动运行已下载的新版本。\nThe update could not be installed; run the downloaded file manually.\n\n{error}"
        ),
    );
}
