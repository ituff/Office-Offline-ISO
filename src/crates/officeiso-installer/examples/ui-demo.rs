//! Development-plan task 2.1 acceptance demo: one window exercising every
//! control kind, the column layout, three-language switching and a
//! background task with progress. Run manually:
//!
//!   cargo run -p officeiso-installer --release --target x86_64-pc-windows-msvc --example ui-demo
//!
//! Keys: 1/2/3 switch zh/en/ja.

#![windows_subsystem = "console"]

use officeiso_core::UiLanguage;
use officeiso_winui::{ControlId, Kind, Place, Rect, Window, run_message_loop};

const ID_LABEL: ControlId = ControlId(1);
const ID_GROUP: ControlId = ControlId(2);
const ID_CHECK: ControlId = ControlId(3);
const ID_RADIO: ControlId = ControlId(4);
const ID_EDIT: ControlId = ControlId(5);
const ID_MULTI: ControlId = ControlId(6);
const ID_COMBO: ControlId = ControlId(7);
const ID_LIST: ControlId = ControlId(8);
const ID_PROGRESS: ControlId = ControlId(9);
const ID_BUTTON: ControlId = ControlId(10);
const ID_LINK: ControlId = ControlId(11);
const ID_LANG_ZH: ControlId = ControlId(12);
const ID_LANG_EN: ControlId = ControlId(13);
const ID_LANG_JA: ControlId = ControlId(14);

fn main() {
    let language = std::env::args()
        .nth(1)
        .map(|arg| match arg.as_str() {
            "zh" => UiLanguage::Zh,
            "ja" => UiLanguage::Ja,
            _ => UiLanguage::En,
        })
        .unwrap_or(UiLanguage::Zh);

    let mut window =
        Window::new("officeiso-winui demo", 560, 430, language).expect("create window");

    let title = window.register_string(
        "演示窗口标题",
        "Demo window title",
        "デモ ウィンドウ タイトル",
    );
    let check_text = window.register_string("复选框控件", "Checkbox control", "チェックボックス");
    let radio_text =
        window.register_string("单选按钮控件", "Radio button control", "ラジオ ボタン");
    let run_text = window.register_string(
        "开始后台任务",
        "Start background task",
        "バックグラウンド実行",
    );
    let link_text = window.register_string("项目主页", "Project home", "プロジェクト ホーム");

    window
        .add_localized(ID_LABEL, Kind::Label, title, Place::Row(22))
        .expect("add label");
    window
        .add_fixed(ID_GROUP, Kind::GroupBox, "Group", Place::Row(96))
        .expect("add group");
    // Children of the group box: explicit logical spots.
    window
        .add_localized(
            ID_CHECK,
            Kind::CheckBox,
            check_text,
            Place::At(Rect {
                x: 30,
                y: 48,
                w: 200,
                h: 20,
            }),
        )
        .expect("add check");
    window
        .add_localized(
            ID_RADIO,
            Kind::RadioButton,
            radio_text,
            Place::At(Rect {
                x: 30,
                y: 76,
                w: 200,
                h: 20,
            }),
        )
        .expect("add radio");
    window
        .add_fixed(ID_EDIT, Kind::SingleLine, "input", Place::Row(28))
        .expect("add edit");
    window
        .add_fixed(
            ID_MULTI,
            Kind::MultiLine,
            "log area\r\nline 2",
            Place::Row(56),
        )
        .expect("add multiline");
    window
        .add_fixed(ID_COMBO, Kind::ComboBox, "", Place::Row(28))
        .expect("add combo");
    window
        .add_fixed(ID_LIST, Kind::CheckList, "", Place::Row(64))
        .expect("add list");
    window
        .add_fixed(ID_PROGRESS, Kind::Progress, "", Place::Row(18))
        .expect("add progress");
    window
        .add_localized(ID_BUTTON, Kind::Button, run_text, Place::Row(30))
        .expect("add button");
    window
        // SysLink needs comctl32 v6 (manifest), which examples do not embed;
        // the real installer binary verifies the hyperlink.
        .add_localized(
            ID_LINK,
            Kind::Label,
            link_text,
            Place::At(Rect {
                x: 16,
                y: 400,
                w: 200,
                h: 20,
            }),
        )
        .expect("add link");
    window
        .add_fixed(
            ID_LANG_ZH,
            Kind::Button,
            "中文",
            Place::At(Rect {
                x: 380,
                y: 396,
                w: 48,
                h: 26,
            }),
        )
        .expect("add zh button");
    window
        .add_fixed(
            ID_LANG_EN,
            Kind::Button,
            "EN",
            Place::At(Rect {
                x: 432,
                y: 396,
                w: 48,
                h: 26,
            }),
        )
        .expect("add en button");
    window
        .add_fixed(
            ID_LANG_JA,
            Kind::Button,
            "日本語",
            Place::At(Rect {
                x: 484,
                y: 396,
                w: 60,
                h: 26,
            }),
        )
        .expect("add ja button");
    window.relayout();

    // Control data.
    window.control(ID_COMBO).set_items(
        &[
            "简体中文 / Chinese".to_string(),
            "English".to_string(),
            "日本語 / Japanese".to_string(),
        ],
        0,
    );
    window.control(ID_LIST).set_list_items(&[
        "alpha".to_string(),
        "beta".to_string(),
        "gamma".to_string(),
    ]);
    window.control(ID_LIST).set_list_checked(1, true);

    window.set_on_command(Box::new(move |window, id, code| {
        match (id, code) {
            (ID_BUTTON, 0) => {
                // Click: run a fake task; progress posts back via WM_TASK_EVENT.
                window.control(ID_BUTTON).set_enabled(false);
                window.control(ID_PROGRESS).set_progress(None);
                window.spawn_task(7, move |emit| {
                    for step in 0..=10u64 {
                        std::thread::sleep(std::time::Duration::from_millis(120));
                        emit(officeiso_winui::TaskEvent::Progress(step * 10));
                    }
                    emit(officeiso_winui::TaskEvent::Done(Ok(100)));
                });
            }
            (ID_LANG_ZH, 0) => window.set_language(UiLanguage::Zh),
            (ID_LANG_EN, 0) => window.set_language(UiLanguage::En),
            (ID_LANG_JA, 0) => window.set_language(UiLanguage::Ja),
            _ => {}
        }
    }));

    window.set_on_task(Box::new(move |window, task_id, event| {
        if task_id != 7 {
            return;
        }
        match event {
            officeiso_winui::TaskEvent::Line(_)
            | officeiso_winui::TaskEvent::Info(_)
            | officeiso_winui::TaskEvent::Stage { .. }
            | officeiso_winui::TaskEvent::Payload(_) => {}
            officeiso_winui::TaskEvent::Progress(percent) => {
                window
                    .control(ID_PROGRESS)
                    .set_progress(Some(percent as u32));
                window.control(ID_MULTI).set_text(&format!(
                    "progress: {percent}%\r\n{}",
                    window.control(ID_MULTI).text()
                ));
            }
            officeiso_winui::TaskEvent::Done(result) => {
                let _ = result;
                window.control(ID_PROGRESS).set_progress(Some(100));
                window.control(ID_BUTTON).set_enabled(true);
            }
        }
    }));

    window.show();
    run_message_loop();
}
