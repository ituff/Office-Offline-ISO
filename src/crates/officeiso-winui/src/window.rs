//! Top-level window: class registration, message loop, DPI handling,
//! layout, custom chrome (header, step bar, cards, footer) and
//! background-task delivery (DESIGN 10.1).

use crate::controls::{self, Control, ControlHandle, ControlId, Kind, Place, Rect, Text};
use crate::strings::StrKey;
use crate::theme::{self, Fonts, Role};
use officeiso_core::UiLanguage;
use std::collections::HashMap;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen, DeleteDC,
    DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GetMonitorInfoW, GetStockObject, HDC,
    HFONT, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, NULL_BRUSH,
    NULL_PEN, PAINTSTRUCT, PS_SOLID, RedrawWindow, RoundRect, SRCCOPY, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, NMHDR, ODT_BUTTON, ODT_STATIC};
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DispatchMessageW, GWLP_USERDATA,
    GetClientRect, GetMessageW, GetWindowTextLengthW, GetWindowTextW, HWND_TOP, IsDialogMessageW,
    MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER,
    SetTimer, SetWindowPos, ShowWindow, TranslateMessage, WINDOW_STYLE, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_NCCREATE, WM_NOTIFY, WM_PAINT, WM_SETFONT,
    WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::w;

/// Message posted by background threads: `wParam` = task id, `lParam` =
/// boxed [`TaskEvent`] pointer (reclaimed by the handler).
pub const WM_TASK_EVENT: u32 = WM_APP + 1;
const TIMER_MARQUEE: usize = 1;

/// While a control is being created, Windows sends EN_CHANGE/WM_NOTIFY
/// synchronously; the app's state is not registered yet, so those
/// notifications are dropped.
static SUPPRESS_COMMANDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Event posted from a background thread.
pub enum TaskEvent {
    Progress(u64),
    /// One output line (activation log, tool output).
    Line(String),
    /// A short status update for a label (self-check results).
    Info(String),
    /// Pipeline stage started (`index`) with an optional 0..=1 fraction.
    Stage {
        index: usize,
        fraction: Option<f32>,
    },
    /// Free-form result payload for the app (it defines the format).
    Payload(String),
    Done(Result<u64, String>),
}

pub type CommandHandler = Box<dyn FnMut(&mut Window, ControlId, u16)>;
pub type TaskHandler = Box<dyn FnMut(&mut Window, u32, TaskEvent)>;

/// Custom window chrome: the title block and the step strip.
#[derive(Clone, Default)]
pub struct Chrome {
    pub title: String,
    pub subtitle: String,
    pub steps: Vec<String>,
    /// Zero-based active step; `None` hides the highlight.
    pub active: Option<usize>,
}

pub(crate) struct WindowState {
    pub language: UiLanguage,
    pub strings: crate::strings::Strings,
    pub client_width_logical: i32,
    pub client_height_logical: i32,
    pub next_row_y: i32,
    pub controls: Vec<Control>,
    pub on_command: Option<CommandHandler>,
    pub on_task: Option<TaskHandler>,
    pub fonts: Fonts,
    pub dpi: u32,
    pub chrome: Option<Chrome>,
    pub cards: Vec<Rect>,
    /// Control ids drawn as the accent (primary) button.
    pub primary: Vec<u16>,
    /// Progress values keyed by HWND; `None` means indeterminate.
    pub progress: HashMap<isize, Option<u32>>,
    pub marquee: i32,
}

/// A native Win32 top-level window with single-column content.
pub struct Window {
    pub(crate) hwnd: HWND,
}

impl Window {
    /// Creates the window (shown on [`Window::show`]).
    pub fn new(
        title: &str,
        logical_width: i32,
        logical_height: i32,
        language: UiLanguage,
    ) -> windows::core::Result<Window> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let class_name = w!("OfficeIsoWindow");

        static REGISTERED: std::sync::Once = std::sync::Once::new();
        let mut register_error = None;
        REGISTERED.call_once(|| unsafe {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                hCursor: windows::Win32::UI::WindowsAndMessaging::LoadCursorW(
                    None,
                    windows::Win32::UI::WindowsAndMessaging::IDC_ARROW,
                )
                .unwrap_or_default(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                register_error = Some(windows::core::Error::from_thread());
            }
        });
        if let Some(error) = register_error {
            return Err(error);
        }

        let title_utf16: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let init = Box::new(WindowState {
            language,
            strings: crate::strings::Strings::new(language),
            client_width_logical: logical_width,
            client_height_logical: logical_height,
            next_row_y: theme::HEADER_H + 18,
            controls: Vec::new(),
            on_command: None,
            on_task: None,
            fonts: Fonts::create(96),
            dpi: 96,
            chrome: None,
            cards: Vec::new(),
            primary: Vec::new(),
            progress: HashMap::new(),
            marquee: 0,
        });
        let init_ptr = Box::into_raw(init);

        let create_result = unsafe {
            CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
                class_name,
                windows::core::PCWSTR(title_utf16.as_ptr()),
                WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0),
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                None,
                None,
                Some(hinstance.into()),
                Some(init_ptr as *const core::ffi::c_void),
            )
        };
        let hwnd = match create_result {
            Ok(hwnd) => hwnd,
            Err(error) => {
                drop(unsafe { Box::from_raw(init_ptr) });
                return Err(error);
            }
        };
        register_main_window(hwnd);
        crate::icon::apply(hwnd);
        let window = Window { hwnd };

        // Fonts at the window's DPI; controls created later pick them up.
        // `OFFICEISO_DPI` overrides the real value so layout can be reviewed at
        // 100/150/200 % without changing the system setting (QA only).
        let dpi = forced_dpi().unwrap_or_else(|| unsafe { GetDpiForWindow(hwnd) });
        window.with_state(|state| {
            state.fonts.destroy();
            state.fonts = Fonts::create(dpi);
            state.dpi = dpi;
        });
        unsafe {
            SetTimer(Some(hwnd), TIMER_MARQUEE, 33, None);
        }

        // Client area of the requested logical size, scaled to this DPI.
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: px(logical_width, dpi),
            bottom: px(logical_height, dpi),
        };
        unsafe {
            let _ = AdjustWindowRectExForDpi(
                &mut rect,
                WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0),
                false,
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
                dpi,
            );
            let outer_w = rect.right - rect.left;
            let outer_h = rect.bottom - rect.top;
            // Center on the work area and clamp to it. Letting the window
            // manager pick the position (`CW_USEDEFAULT`) drifts downward on
            // each launch, and on a 1024x768 screen the footer row ends up
            // behind the taskbar where the user cannot reach it.
            let (mut x, mut y, mut w, mut h) = (CW_USEDEFAULT, CW_USEDEFAULT, outer_w, outer_h);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info)
                .as_bool()
            {
                let work = info.rcWork;
                let (work_w, work_h) = (work.right - work.left, work.bottom - work.top);
                w = outer_w.min(work_w);
                h = outer_h.min(work_h);
                x = work.left + (work_w - w) / 2;
                y = work.top + (work_h - h) / 2;
            }
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOZORDER);
        }
        Ok(window)
    }

    fn with_state<R>(&self, f: impl FnOnce(&mut WindowState) -> R) -> R {
        unsafe {
            let ptr = user_data(self.hwnd) as *mut WindowState;
            f(&mut *ptr)
        }
    }

    /// Registers a localized string in the window's table; the returned
    /// key can be used with [`Window::add_localized`].
    pub fn register_string(&mut self, zh: &str, en: &str, ja: &str) -> StrKey {
        self.with_state(|state| state.strings.add(zh, en, ja))
    }

    pub fn set_on_command(&mut self, handler: CommandHandler) {
        self.with_state(|state| state.on_command = Some(handler));
    }

    pub fn set_on_task(&mut self, handler: TaskHandler) {
        self.with_state(|state| state.on_task = Some(handler));
    }

    /// Installs the title block and step strip.
    pub fn set_chrome(&mut self, chrome: Chrome) {
        self.with_state(|state| state.chrome = Some(chrome));
        self.invalidate();
    }

    /// Updates only the subtitle (page-level hint under the title).
    pub fn set_subtitle(&mut self, subtitle: &str) {
        self.with_state(|state| {
            if let Some(chrome) = state.chrome.as_mut() {
                chrome.subtitle = subtitle.to_string();
            }
        });
        self.invalidate();
    }

    /// Marks a rectangle as a white card painted behind the controls.
    pub fn add_card(&mut self, rect: Rect) {
        self.with_state(|state| state.cards.push(rect));
        self.invalidate();
    }

    /// Clears cards and controls (page switch).
    pub fn reset_page(&mut self) {
        self.clear_content();
        self.with_state(|state| state.cards.clear());
        self.invalidate();
    }

    /// Adds a control with fixed (data) text.
    pub fn add_fixed(
        &mut self,
        id: ControlId,
        kind: Kind,
        text: &str,
        place: Place,
    ) -> windows::core::Result<()> {
        self.add_control(id, kind, Text::Fixed(text.to_string()), place, Role::Body)
    }

    /// Adds a label with a semantic role (font + color).
    pub fn add_label(
        &mut self,
        id: ControlId,
        text: &str,
        role: Role,
        place: Place,
    ) -> windows::core::Result<()> {
        self.add_control(id, Kind::Label, Text::Fixed(text.to_string()), place, role)
    }

    /// Adds a control whose text resolves from the string table and
    /// re-resolves on [`Window::set_language`].
    pub fn add_localized(
        &mut self,
        id: ControlId,
        kind: Kind,
        key: StrKey,
        place: Place,
    ) -> windows::core::Result<()> {
        self.add_control(id, kind, Text::Localized(key), place, Role::Body)
    }

    fn add_control(
        &mut self,
        id: ControlId,
        kind: Kind,
        text: Text,
        place: Place,
        role: Role,
    ) -> windows::core::Result<()> {
        let (resolved, localized) = match &text {
            Text::Fixed(text) => (text.clone(), None),
            Text::Localized(key) => {
                let resolved = self.with_state(|state| state.strings.get(*key).to_string());
                (resolved, Some(*key))
            }
        };
        let parent = self.hwnd;
        let logical_rect = match place {
            Place::Row(height) => {
                let y = self.with_state(|state| state.next_row_y);
                self.with_state(|state| state.next_row_y += height + theme::ROW_GAP);
                Rect {
                    x: theme::PAGE_MARGIN,
                    y,
                    w: 0,
                    h: height,
                } // w = 0 marks auto width
            }
            Place::At(rect) => rect,
        };
        self.with_state(|state| {
            // A repeated id makes `control()` hand back the first match, so the
            // page would silently drive the wrong widget.
            debug_assert!(
                !state.controls.iter().any(|control| control.id == id),
                "duplicate control id {}",
                id.0
            );
            SUPPRESS_COMMANDS.store(true, std::sync::atomic::Ordering::SeqCst);
            let created = controls::create(
                id,
                kind,
                &resolved,
                logical_rect,
                state.dpi,
                parent,
                state.fonts.for_role(role),
                localized,
                role,
            );
            SUPPRESS_COMMANDS.store(false, std::sync::atomic::Ordering::SeqCst);
            let control = created?;
            state.controls.push(control);
            Ok(())
        })
    }

    /// Re-applies the role's font and color to an existing label.
    pub fn set_role(&mut self, id: ControlId, role: Role) {
        let (hwnd, font) = self.with_state(|state| {
            let font = state.fonts.for_role(role);
            let control = state
                .controls
                .iter_mut()
                .find(|control| control.id == id)
                .expect("control id registered");
            control.role = role;
            (control.hwnd, font)
        });
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                hwnd,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    /// Draws a button with the accent fill (the page's primary action).
    pub fn set_primary(&mut self, id: ControlId, primary: bool) {
        let hwnd = self.with_state(|state| {
            if primary {
                if !state.primary.contains(&id.0) {
                    state.primary.push(id.0);
                }
            } else {
                state.primary.retain(|value| *value != id.0);
            }
            state
                .controls
                .iter()
                .find(|control| control.id == id)
                .map(|control| control.hwnd)
        });
        if let Some(hwnd) = hwnd {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
    }

    /// Gives auto-width rows the current column width, then re-positions
    /// everything at the current DPI.
    pub fn relayout(&mut self) {
        let width = self.with_state(|state| state.client_width_logical - 2 * theme::PAGE_MARGIN);
        self.with_state(|state| {
            for control in &mut state.controls {
                if control.logical_rect.w == 0 {
                    control.logical_rect.w = width;
                }
                controls::reposition(control, state.dpi);
            }
        });
        self.invalidate();
    }

    /// Applies a language switch: re-resolves every `Localized` text.
    pub fn set_language(&mut self, language: UiLanguage) {
        self.with_state(|state| {
            state.language = language;
            state.strings.set_language(language);
        });
        let updates: Vec<(HWND, String)> = self.with_state(|state| {
            state
                .controls
                .iter()
                .filter_map(|control| {
                    control
                        .localized
                        .map(|key| (control.hwnd, state.strings.get(key).to_string()))
                })
                .collect()
        });
        for (hwnd, text) in updates {
            let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
                    hwnd,
                    windows::core::PCWSTR(utf16.as_ptr()),
                );
            }
        }
    }

    pub fn language(&self) -> UiLanguage {
        self.with_state(|state| state.language)
    }

    /// Copyable handle to a registered control. Panics on unknown ids
    /// (caller bugs, not runtime input).
    pub fn control(&self, id: ControlId) -> ControlHandle {
        let hwnd = self.with_state(|state| {
            state
                .controls
                .iter()
                .find(|control| control.id == id)
                .expect("control id registered")
                .hwnd
        });
        ControlHandle { hwnd }
    }

    /// Convenience wrappers used by the pages.
    pub fn set_text(&self, id: ControlId, text: &str) {
        self.control(id).set_text(text);
    }

    pub fn text_of(&self, id: ControlId) -> String {
        self.control(id).text()
    }

    /// Like [`Window::text_of`] but returns `None` when the control is not
    /// registered (stale notification from a previous page).
    pub fn text_if_present(&self, id: ControlId) -> Option<String> {
        let hwnd = self.with_state(|state| {
            state
                .controls
                .iter()
                .find(|control| control.id == id)
                .map(|control| control.hwnd)
        })?;
        Some(ControlHandle { hwnd }.text())
    }

    pub fn set_enabled(&self, id: ControlId, enabled: bool) {
        self.control(id).set_enabled(enabled);
    }

    pub fn is_enabled(&self, id: ControlId) -> bool {
        self.control(id).is_enabled()
    }

    /// Selects one radio button of a group. `BM_SETCHECK` alone is not enough:
    /// the auto-radio keeps the previous member ticked, so the others are
    /// cleared explicitly. No click is involved, so no click handler runs and
    /// a page that re-renders on click cannot loop.
    pub fn select_radio(&self, id: ControlId) {
        let others: Vec<ControlHandle> = self.with_state(|state| {
            state
                .controls
                .iter()
                .filter(|control| control.kind == Kind::RadioButton && control.id != id)
                .map(|control| ControlHandle { hwnd: control.hwnd })
                .collect()
        });
        for other in others {
            other.set_checked(false);
        }
        self.control(id).set_checked(true);
    }

    pub fn set_checked(&self, id: ControlId, checked: bool) {
        self.control(id).set_checked(checked);
    }

    pub fn is_checked(&self, id: ControlId) -> bool {
        self.control(id).is_checked()
    }

    /// Sets a progress control: `Some(0..=100)` or `None` for marquee.
    pub fn set_progress(&self, id: ControlId, percent: Option<u32>) {
        let hwnd = self.with_state(|state| {
            let hwnd = state
                .controls
                .iter()
                .find(|control| control.id == id)
                .expect("control id registered")
                .hwnd;
            state.progress.insert(hwnd.0 as isize, percent);
            hwnd
        });
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    pub fn client_width(&self) -> i32 {
        self.with_state(|state| state.client_width_logical)
    }

    pub fn client_height(&self) -> i32 {
        self.with_state(|state| state.client_height_logical)
    }

    /// Removes all controls (wizard page switch) and rewinds the layout.
    pub fn clear_content(&mut self) {
        let controls = self.with_state(|state| std::mem::take(&mut state.controls));
        for control in controls {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(control.hwnd);
            }
        }
        self.with_state(|state| {
            state.next_row_y = theme::HEADER_H + 18;
            state.progress.clear();
        });
    }

    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
        }
    }

    /// Runs `work` on a background thread; `emit` posts [`TaskEvent`]s to
    /// the registered task handler. Only message posts cross threads.
    pub fn spawn_task<F>(&self, task_id: u32, work: F)
    where
        F: FnOnce(&mut dyn FnMut(TaskEvent)) + Send + 'static,
    {
        // HWND is a plain handle value and PostMessageW is thread-safe; this
        // wrapper only exists to carry it into the worker thread.
        struct SendHwnd(HWND);
        unsafe impl Send for SendHwnd {}
        let hwnd = SendHwnd(self.hwnd);
        let target = hwnd.0.0 as isize; // raw handle value is a plain integer
        std::thread::spawn(move || {
            let emit = |event: TaskEvent| unsafe {
                let payload = Box::into_raw(Box::new(event));
                let _ = PostMessageW(
                    Some(HWND(target as *mut core::ffi::c_void)),
                    WM_TASK_EVENT,
                    WPARAM(task_id as usize),
                    LPARAM(payload as isize),
                );
            };
            let mut sink = |event: TaskEvent| emit(event);
            work(&mut sink);
        });
    }

    fn handle_task(&mut self, task_id: u32, event: TaskEvent) {
        // The handler needs &mut Window; keep the state borrow scoped out.
        let stored = self.with_state(|state| state.on_task.is_some());
        if stored {
            let mut handler = self.with_state(|state| state.on_task.take());
            if let Some(handler) = handler.as_mut() {
                handler(self, task_id, event);
            }
            self.with_state(|state| state.on_task = handler);
        }
    }

    fn handle_command(&mut self, id: ControlId, code: u16) {
        let stored = self.with_state(|state| state.on_command.is_some());
        if stored {
            let mut handler = self.with_state(|state| state.on_command.take());
            if let Some(handler) = handler.as_mut() {
                handler(self, id, code);
            }
            self.with_state(|state| state.on_command = handler);
        }
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCREATE => unsafe {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            let init = Box::from_raw(cs.lpCreateParams as *mut WindowState);
            set_user_data(hwnd, Box::into_raw(init) as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        },
        WM_DESTROY => unsafe {
            let ptr = user_data(hwnd) as *mut WindowState;
            if !ptr.is_null() {
                let state = Box::from_raw(ptr);
                state.fonts.destroy();
                drop(state);
                set_user_data(hwnd, 0);
            }
            // Only the main window ends the message loop; secondary windows
            // (About) close without quitting the app.
            if is_main_window(hwnd) {
                PostQuitMessage(0);
            }
            LRESULT(0)
        },
        _ => unsafe {
            if (msg == WM_COMMAND || msg == WM_NOTIFY)
                && SUPPRESS_COMMANDS.load(std::sync::atomic::Ordering::SeqCst)
            {
                return LRESULT(0);
            }
            let ptr = user_data(hwnd) as *mut WindowState;
            if ptr.is_null() {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let state = &mut *ptr;
            match msg {
                WM_COMMAND => {
                    let id = ControlId((wparam.0 & 0xFFFF) as u16);
                    let code = (wparam.0 >> 16) as u16;
                    let mut window = Window { hwnd };
                    window.handle_command(id, code);
                    LRESULT(0)
                }
                WM_NOTIFY => {
                    // List-view checkboxes arrive as LVN_ITEMCHANGED; the
                    // app only needs the control id, so forward it as a
                    // command with the notification code.
                    let header = &*(lparam.0 as *const NMHDR);
                    let mut window = Window { hwnd };
                    window.handle_command(ControlId(header.idFrom as u16), header.code as u16);
                    LRESULT(0)
                }
                WM_TASK_EVENT => {
                    let task_id = wparam.0 as u32;
                    let event = Box::from_raw(lparam.0 as *mut TaskEvent);
                    let mut window = Window { hwnd };
                    window.handle_task(task_id, *event);
                    LRESULT(0)
                }
                WM_DPICHANGED => {
                    let new_dpi = (wparam.0 & 0xFFFF) as u32;
                    // The outer `_` arm is an unsafe block; the suggested
                    // RECT pointer is valid for the duration of the call.
                    let suggested = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOP),
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    state.fonts.destroy();
                    state.fonts = Fonts::create(new_dpi);
                    state.dpi = new_dpi;
                    let mut window = Window { hwnd };
                    window.relayout();
                    LRESULT(0)
                }
                WM_ERASEBKGND => LRESULT(1),
                WM_PAINT => {
                    paint(hwnd, state);
                    LRESULT(0)
                }
                WM_TIMER if wparam.0 == TIMER_MARQUEE => {
                    state.marquee = (state.marquee + 4) % 120;
                    let busy: Vec<HWND> = state
                        .progress
                        .iter()
                        .filter(|(_, value)| value.is_none())
                        .map(|(hwnd, _)| HWND(*hwnd as *mut core::ffi::c_void))
                        .collect();
                    for control in busy {
                        let _ = InvalidateRect(Some(control), None, false);
                    }
                    LRESULT(0)
                }
                WM_CTLCOLORSTATIC => {
                    let control = HWND(lparam.0 as *mut core::ffi::c_void);
                    let entry = state.controls.iter().find(|entry| entry.hwnd == control);
                    let role = entry.map(|entry| entry.role).unwrap_or(Role::Body);
                    let kind = entry.map(|entry| entry.kind).unwrap_or(Kind::Label);
                    let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
                    let disabled =
                        !windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(control)
                            .as_bool();
                    SetTextColor(
                        hdc,
                        COLORREF(if disabled { theme::FAINT } else { role.color() }),
                    );
                    SetBkColor(hdc, COLORREF(theme::SURFACE));
                    SetBkMode(hdc, TRANSPARENT);
                    // Labels are transparent: a solid brush here would paint an
                    // opaque rectangle that spills past the card they sit on.
                    // Read-only/disabled edits must still erase their own
                    // background, and a grey fill is the only visible cue that
                    // a field is switched off.
                    match kind {
                        Kind::Label | Kind::Hyperlink => {
                            LRESULT(GetStockObject(NULL_BRUSH).0 as isize)
                        }
                        // Only text fields get the grey fill: a disabled button
                        // would paint a grey band across its whole label.
                        Kind::SingleLine
                        | Kind::MultiLine
                        | Kind::ReadOnly
                        | Kind::ReadOnlyLine
                        | Kind::ComboBox
                            if disabled =>
                        {
                            LRESULT(theme::brush(theme::rgb(0xF2, 0xF4, 0xF7)).0 as isize)
                        }
                        _ => LRESULT(theme::brush(theme::SURFACE).0 as isize),
                    }
                }
                WM_CTLCOLORBTN => {
                    let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
                    SetBkColor(hdc, COLORREF(theme::SURFACE));
                    LRESULT(theme::brush(theme::SURFACE).0 as isize)
                }
                WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                    let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
                    SetBkColor(hdc, COLORREF(theme::SURFACE));
                    SetTextColor(hdc, COLORREF(theme::TEXT));
                    LRESULT(theme::brush(theme::SURFACE).0 as isize)
                }
                WM_DRAWITEM => {
                    let item = &*(lparam.0 as *const DRAWITEMSTRUCT);
                    match item.CtlType {
                        ODT_BUTTON => draw_button(item, state),
                        ODT_STATIC => draw_progress(item, state),
                        _ => {}
                    }
                    LRESULT(1)
                }
                WM_CLOSE => {
                    let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        },
    }
}

// ---------------------------------------------------------------------------
// Custom painting
// ---------------------------------------------------------------------------

fn paint(hwnd: HWND, state: &mut WindowState) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let width = client.right - client.left;
        let height = client.bottom - client.top;

        // Double buffer: the chrome and cards repaint on every resize.
        let mem = CreateCompatibleDC(Some(hdc));
        let bitmap = CreateCompatibleBitmap(hdc, width.max(1), height.max(1));
        let old = SelectObject(mem, bitmap.into());

        fill(mem, client, theme::BG);
        if let Some(chrome) = &state.chrome {
            draw_chrome(mem, state, chrome, width);
        }
        for card in state.cards.clone() {
            let rect = scale_rect(card, state.dpi);
            round_rect(
                mem,
                rect,
                theme::RADIUS,
                theme::SURFACE,
                Some(theme::BORDER),
            );
        }
        draw_footer(mem, state, width, height);

        let _ = BitBlt(hdc, 0, 0, width, height, Some(mem), 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
        // The blit above covers the whole client, child controls included, so
        // they have to redraw afterwards or they vanish. Only the children are
        // repainted (and immediately): invalidating the parent here would loop.
        for control in &state.controls {
            let _ = RedrawWindow(
                Some(control.hwnd),
                None,
                None,
                // RDW_INVALIDATE | RDW_UPDATENOW | RDW_NOERASE
                windows::Win32::Graphics::Gdi::REDRAW_WINDOW_FLAGS(0x0001 | 0x0100 | 0x0020),
            );
        }
    }
}

fn draw_chrome(hdc: HDC, state: &WindowState, chrome: &Chrome, width: i32) {
    let scale = |value: i32| px(value, state.dpi);
    let header_h = scale(theme::HEADER_H);
    unsafe {
        fill(
            hdc,
            RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: header_h,
            },
            theme::SURFACE,
        );
        fill(
            hdc,
            RECT {
                left: 0,
                top: header_h - scale(1),
                right: width,
                bottom: header_h,
            },
            theme::BORDER,
        );
        // Accent bar left of the title.
        fill(
            hdc,
            RECT {
                left: scale(24),
                top: scale(24),
                right: scale(28),
                bottom: scale(62),
            },
            theme::ACCENT,
        );
        text(
            hdc,
            &chrome.title,
            RECT {
                left: scale(38),
                top: scale(20),
                right: width - scale(24),
                bottom: scale(54),
            },
            state.fonts.display,
            theme::TEXT,
            0x0000_0004 | 0x0000_0020, // VCENTER | SINGLELINE (left is 0)
        );
        text(
            hdc,
            &chrome.subtitle,
            RECT {
                left: scale(38),
                top: scale(56),
                right: width - scale(24),
                bottom: scale(80),
            },
            state.fonts.small,
            theme::MUTED,
            0x0000_0004 | 0x0000_0020,
        );
    }
    if chrome.steps.is_empty() {
        return;
    }
    let count = chrome.steps.len() as i32;
    let margin = scale(32);
    let slot = ((width - 2 * margin) / count).max(scale(90));
    let circle = scale(26);
    let top = scale(theme::HEADER_H) - scale(46);
    for (index, label) in chrome.steps.iter().enumerate() {
        let index = index as i32;
        let x = margin + slot * index;
        let done = chrome.active.is_some_and(|active| index < active as i32);
        let active = chrome.active == Some(index as usize);
        // Three distinct states so the current step is unambiguous:
        // done = soft accent disc, current = solid accent disc, future = outline.
        let (disc, ring, ink) = if active {
            (theme::ACCENT, theme::ACCENT, theme::SURFACE)
        } else if done {
            (theme::ACCENT_SOFT, theme::ACCENT_SOFT, theme::ACCENT)
        } else {
            (theme::SURFACE, theme::BORDER_STRONG, theme::MUTED)
        };
        unsafe {
            let brush = theme::brush(disc);
            let pen = CreatePen(PS_SOLID, scale(1), COLORREF(ring));
            let old_brush = SelectObject(hdc, brush.into());
            let old_pen = SelectObject(hdc, pen.into());
            let _ = Ellipse(hdc, x, top, x + circle, top + circle);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(pen.into());
            let number = format!("{}", index + 1);
            text(
                hdc,
                &number,
                RECT {
                    left: x,
                    top,
                    right: x + circle,
                    bottom: top + circle,
                },
                state.fonts.small,
                ink,
                0x0000_0001 | 0x0000_0004 | 0x0000_0020, // CENTER | VCENTER | SINGLELINE
            );
            text(
                hdc,
                label,
                RECT {
                    left: x + circle + scale(10),
                    top,
                    right: x + slot - scale(4),
                    bottom: top + circle,
                },
                state.fonts.body,
                if active {
                    theme::TEXT
                } else if done {
                    theme::ACCENT
                } else {
                    theme::MUTED
                },
                0x0000_0004 | 0x0000_0020,
            );
        }
    }
}

fn draw_footer(hdc: HDC, state: &WindowState, width: i32, height: i32) {
    let footer_top = height - px(theme::FOOTER_H, state.dpi);
    unsafe {
        fill(
            hdc,
            RECT {
                left: 0,
                top: footer_top,
                right: width,
                bottom: height,
            },
            theme::BG,
        );
        fill(
            hdc,
            RECT {
                left: 0,
                top: footer_top,
                right: width,
                bottom: footer_top + px(1, state.dpi),
            },
            theme::BORDER,
        );
    }
}

fn draw_button(item: &DRAWITEMSTRUCT, state: &WindowState) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let disabled = item.itemState.0 & 0x0000_0004 != 0; // ODS_DISABLED
    let pressed = item.itemState.0 & 0x0000_0001 != 0; // ODS_SELECTED
    let primary = state.primary.contains(&(item.CtlID as u16));
    let (fill_color, border, text_color) = if disabled {
        (theme::rgb(0xF2, 0xF4, 0xF7), theme::BORDER, theme::FAINT)
    } else if primary {
        (
            if pressed {
                theme::ACCENT_DARK
            } else {
                theme::ACCENT
            },
            theme::ACCENT,
            theme::SURFACE,
        )
    } else if pressed {
        (
            theme::rgb(0xF2, 0xF4, 0xF7),
            theme::BORDER_STRONG,
            theme::TEXT,
        )
    } else {
        (theme::SURFACE, theme::BORDER_STRONG, theme::TEXT)
    };
    unsafe {
        round_rect(hdc, rect, 6, fill_color, Some(border));
        let len = GetWindowTextLengthW(item.hwndItem);
        if len > 0 {
            let mut buffer = vec![0u16; (len + 1) as usize];
            GetWindowTextW(item.hwndItem, &mut buffer);
            let buffer = buffer.as_mut_slice();
            let font = if primary {
                state.fonts.body_bold
            } else {
                state.fonts.body
            };
            text_raw(
                hdc,
                buffer,
                rect,
                font,
                text_color,
                0x0000_0001 | 0x0000_0004 | 0x0000_0020, // CENTER | VCENTER | SINGLELINE
            );
        }
    }
}

fn draw_progress(item: &DRAWITEMSTRUCT, state: &WindowState) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let height = px(8, state.dpi).max(6);
    let top = rect.top + (rect.bottom - rect.top - height) / 2;
    let track = RECT {
        left: rect.left,
        top,
        right: rect.right,
        bottom: top + height,
    };
    unsafe {
        round_rect(hdc, track, height / 2, theme::rgb(0xEA, 0xEC, 0xF0), None);
        match state
            .progress
            .get(&(item.hwndItem.0 as isize))
            .copied()
            .flatten()
        {
            Some(percent) => {
                let width = (rect.right - rect.left) * percent.min(100) as i32 / 100;
                if width > 0 {
                    round_rect(
                        hdc,
                        RECT {
                            left: rect.left,
                            top,
                            right: rect.left + width,
                            bottom: top + height,
                        },
                        height / 2,
                        theme::ACCENT,
                        None,
                    );
                }
            }
            None => {
                // Marquee: a 28% segment sliding across the track.
                let total = (rect.right - rect.left).max(1);
                let segment = (total * 28 / 100).max(40);
                let travel = total + segment;
                let offset = state.marquee * total / 120;
                let left = rect.left - segment + offset;
                let visible_left = left.max(rect.left);
                let visible_right = (left + segment).min(rect.right);
                if visible_right > visible_left {
                    round_rect(
                        hdc,
                        RECT {
                            left: visible_left,
                            top,
                            right: visible_right,
                            bottom: top + height,
                        },
                        height / 2,
                        theme::ACCENT,
                        None,
                    );
                }
                let _ = travel;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// GDI helpers
// ---------------------------------------------------------------------------

fn scale_rect(rect: Rect, dpi: u32) -> RECT {
    RECT {
        left: px(rect.x, dpi),
        top: px(rect.y, dpi),
        right: px(rect.x + rect.w, dpi),
        bottom: px(rect.y + rect.h, dpi),
    }
}

/// Logical (96 DPI) pixels to physical pixels, rounded.
pub(crate) fn px(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

/// `OFFICEISO_DPI=192` forces the scale factor. Screenshot QA only: the
/// system setting cannot be changed per process, and reviewing the layout at
/// 200 % otherwise means logging out.
fn forced_dpi() -> Option<u32> {
    std::env::var("OFFICEISO_DPI")
        .ok()?
        .parse::<u32>()
        .ok()
        .filter(|dpi| (96..=384).contains(dpi))
}

unsafe fn fill(hdc: HDC, rect: RECT, color: u32) {
    unsafe {
        let brush = theme::brush(color);
        FillRect(hdc, &rect, brush);
    }
}

unsafe fn round_rect(hdc: HDC, rect: RECT, radius: i32, fill_color: u32, border: Option<u32>) {
    unsafe {
        let brush = theme::brush(fill_color);
        let old_brush = SelectObject(hdc, brush.into());
        let (pen, old_pen) = match border {
            Some(color) => {
                let pen = CreatePen(PS_SOLID, 1, COLORREF(color));
                let old = SelectObject(hdc, pen.into());
                (Some(pen), Some(old))
            }
            None => {
                let pen = GetStockObject(NULL_PEN);
                let old = SelectObject(hdc, pen);
                (None, Some(old))
            }
        };
        let _ = RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius * 2,
            radius * 2,
        );
        SelectObject(hdc, old_brush);
        if let Some(old) = old_pen {
            SelectObject(hdc, old);
        }
        if let Some(pen) = pen {
            let _ = DeleteObject(pen.into());
        }
    }
}

unsafe fn text(hdc: HDC, value: &str, rect: RECT, font: HFONT, color: u32, format: u32) {
    let mut buffer: Vec<u16> = value.encode_utf16().collect();
    unsafe {
        text_raw(hdc, &mut buffer, rect, font, color, format);
    }
}

unsafe fn text_raw(
    hdc: HDC,
    buffer: &mut [u16],
    mut rect: RECT,
    font: HFONT,
    color: u32,
    format: u32,
) {
    unsafe {
        let old_font = SelectObject(hdc, font.into());
        SetTextColor(hdc, COLORREF(color));
        SetBkMode(hdc, TRANSPARENT);
        DrawTextW(
            hdc,
            buffer,
            &mut rect,
            windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(format),
        );
        SelectObject(hdc, old_font);
    }
}

// ---------------------------------------------------------------------------
// Message loop and window bookkeeping
// ---------------------------------------------------------------------------

/// Runs the message loop until the last window closes.
pub fn run_message_loop() {
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // Dialog semantics: Tab moves focus, Enter presses the default
            // button, Esc is left to the window (accessibility + tests).
            let main = main_window();
            if !main.is_invalid() && IsDialogMessageW(main, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// The first window created in this process becomes the main window and
/// owns the message loop's lifetime.
static MAIN_HWND: std::sync::Mutex<isize> = std::sync::Mutex::new(0);

fn register_main_window(hwnd: HWND) {
    let mut guard = MAIN_HWND.lock().expect("main hwnd");
    if *guard == 0 {
        *guard = hwnd.0 as isize;
    }
}

fn is_main_window(hwnd: HWND) -> bool {
    *MAIN_HWND.lock().expect("main hwnd") == hwnd.0 as isize
}

/// Pointer-width adapter around SetWindowLongPtrW / SetWindowLongW.
#[cfg(target_pointer_width = "64")]
unsafe fn set_user_data(hwnd: HWND, value: isize) {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd, GWLP_USERDATA, value);
    }
}

#[cfg(target_pointer_width = "32")]
unsafe fn set_user_data(hwnd: HWND, value: isize) {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowLongW(hwnd, GWLP_USERDATA, value as i32);
    }
}

/// Pointer-width adapter around GetWindowLongPtrW / GetWindowLongW.
#[cfg(target_pointer_width = "64")]
unsafe fn user_data(hwnd: HWND) -> isize {
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA) }
}

#[cfg(target_pointer_width = "32")]
unsafe fn user_data(hwnd: HWND) -> isize {
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(hwnd, GWLP_USERDATA) as isize }
}

fn main_window() -> HWND {
    let value = *MAIN_HWND.lock().expect("main hwnd");
    HWND(value as *mut core::ffi::c_void)
}

impl Window {
    /// Closes this window (posts WM_CLOSE; the main window quits the loop,
    /// secondary windows just disappear).
    pub fn close(&self) {
        unsafe {
            let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    /// Copies text to the clipboard, owned by this window.
    pub fn copy_to_clipboard(&self, text: &str) {
        crate::copy_text(self.hwnd, text);
    }

    /// Shows the modern folder picker; `None` when the user cancels.
    pub fn pick_folder(&self, title: &str) -> Option<std::path::PathBuf> {
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree,
        };
        use windows::Win32::UI::Shell::{
            FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
            SIGDN_FILESYSPATH,
        };
        unsafe {
            // S_FALSE (already initialized) and RPC_E_CHANGED_MODE are fine.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let options = dialog.GetOptions().unwrap_or_default();
            let _ = dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
            let title_utf16: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = dialog.SetTitle(windows::core::PCWSTR(title_utf16.as_ptr()));
            if dialog.Show(Some(self.hwnd)).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let text = name.to_string().ok();
            CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
            text.map(std::path::PathBuf::from)
        }
    }
}
