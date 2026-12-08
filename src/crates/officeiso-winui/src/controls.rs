//! Native Win32 controls (DESIGN 10.1): thin safe wrappers over the
//! system control classes.
//!
//! [`Control`] is the window's bookkeeping record; [`ControlHandle`] is a
//! copyable view the app uses to read and mutate a control.

use crate::strings::StrKey;
use crate::theme::Role;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, EM_REPLACESEL, EM_SETSEL, LIST_VIEW_ITEM_STATE_FLAGS, LVCOLUMNW,
    LVIF_TEXT, LVITEMW, LVM_DELETEALLITEMS, LVM_GETITEMCOUNT, LVM_GETITEMSTATE, LVM_INSERTCOLUMNW,
    LVM_INSERTITEMW, LVM_SETCOLUMNWIDTH, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMSTATE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::HMENU;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, BM_GETCHECK, BM_SETCHECK, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL,
    CreateWindowExW, GetWindowTextLengthW, GetWindowTextW, SendMessageW, SetWindowTextW,
    WINDOW_STYLE, WM_SETFONT, WS_BORDER, WS_CHILD, WS_EX_CLIENTEDGE, WS_TABSTOP, WS_VISIBLE,
    WS_VSCROLL,
};
use windows::core::PCWSTR;

/// Identifier of a control inside one window; assigned by the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlId(pub u16);

/// How a control's text resolves. `Localized` re-resolves on language
/// switch; `Fixed` is data (list entries, user values).
#[derive(Clone, Debug)]
pub enum Text {
    Fixed(String),
    Localized(StrKey),
}

/// Which native control class to instantiate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Label,
    Button,
    CheckBox,
    RadioButton,
    GroupBox,
    SingleLine,
    MultiLine,
    /// Multi-line edit that the user cannot type into (logs, summaries).
    ReadOnly,
    /// Single-line read-only field (hashes, paths).
    ReadOnlyLine,
    ComboBox,
    ListBox,
    CheckList,
    Progress,
    Hyperlink,
    /// Static picture (SS_BITMAP); set via ControlHandle::set_picture_file.
    Picture,
}

/// Placement: next automatic column row, or an explicit logical spot.
#[derive(Clone, Copy)]
pub enum Place {
    Row(i32),
    At(crate::controls::Rect),
}

/// Logical-px rectangle (96 DPI base).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The window's bookkeeping for one control.
pub(crate) struct Control {
    pub id: ControlId,
    pub kind: Kind,
    pub hwnd: HWND,
    pub localized: Option<StrKey>,
    /// Logical rect; `w == 0` marks an automatic row (full column width).
    pub logical_rect: crate::controls::Rect,
    pub role: Role,
}

/// Copyable handle to a control; the app keeps these to read/mutate.
#[derive(Clone, Copy)]
pub struct ControlHandle {
    pub(crate) hwnd: HWND,
}

impl ControlHandle {
    pub fn set_text(&self, text: &str) {
        let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(utf16.as_ptr()));
        }
    }

    pub fn text(&self) -> String {
        unsafe {
            let len = GetWindowTextLengthW(self.hwnd);
            if len == 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            GetWindowTextW(self.hwnd, &mut buf);
            let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..end])
        }
    }

    /// Edit controls: grey hint text shown while the field is empty.
    pub fn set_cue_banner(&self, text: &str) {
        const EM_SETCUEBANNER: u32 = 0x1501;
        let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            SendMessageW(
                self.hwnd,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(utf16.as_ptr() as isize)),
            );
        }
    }

    /// Appends a line to a multi-line edit (log boxes).
    pub fn append_line(&self, line: &str) {
        let mut utf16: Vec<u16> = line.encode_utf16().collect();
        utf16.push(b'\r' as u16);
        utf16.push(b'\n' as u16);
        unsafe {
            SendMessageW(
                self.hwnd,
                EM_SETSEL,
                Some(WPARAM(usize::MAX)),
                Some(LPARAM(-1)),
            );
            SendMessageW(
                self.hwnd,
                EM_REPLACESEL,
                Some(WPARAM(0)),
                Some(LPARAM(utf16.as_ptr() as isize)),
            );
        }
    }

    pub fn set_checked(&self, checked: bool) {
        unsafe {
            SendMessageW(
                self.hwnd,
                BM_SETCHECK,
                Some(WPARAM(if checked {
                    BST_CHECKED.0 as usize
                } else {
                    BST_UNCHECKED.0 as usize
                })),
                None,
            );
        }
    }

    pub fn is_checked(&self) -> bool {
        unsafe { SendMessageW(self.hwnd, BM_GETCHECK, None, None).0 as u32 == BST_CHECKED.0 }
    }

    /// Clicks the control. For a radio button this is the only way to move
    /// the selection: `BM_SETCHECK` leaves the previously checked sibling
    /// ticked.
    pub fn click(&self) {
        unsafe {
            SendMessageW(self.hwnd, BM_CLICK, None, None);
        }
    }

    pub fn is_enabled(&self) -> bool {
        unsafe { IsWindowEnabled(self.hwnd).as_bool() }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = unsafe { EnableWindow(self.hwnd, enabled) }; // BOOL ignored by design
    }

    pub fn set_focus(&self) {
        let _ = unsafe { SetFocus(Some(self.hwnd)) };
    }

    /// ComboBox: replaces items and selects `selected`.
    pub fn set_items(&self, items: &[String], selected: usize) {
        unsafe {
            SendMessageW(self.hwnd, CB_RESETCONTENT, None, None);
            for item in items {
                let utf16: Vec<u16> = item.encode_utf16().chain(std::iter::once(0)).collect();
                SendMessageW(
                    self.hwnd,
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(utf16.as_ptr() as isize)),
                );
            }
            if !items.is_empty() {
                SendMessageW(
                    self.hwnd,
                    CB_SETCURSEL,
                    Some(WPARAM(selected.min(items.len() - 1))),
                    None,
                );
            }
        }
    }

    /// ComboBox: index of the selected item.
    pub fn selected_index(&self) -> Option<usize> {
        let index = unsafe { SendMessageW(self.hwnd, CB_GETCURSEL, None, None).0 };
        if index < 0 {
            None
        } else {
            Some(index as usize)
        }
    }

    /// ListBox: replaces items and selects `selected`.
    pub fn set_list_box(&self, items: &[String], selected: Option<usize>) {
        const LB_RESETCONTENT: u32 = 0x0184;
        const LB_ADDSTRING: u32 = 0x0180;
        const LB_SETCURSEL: u32 = 0x0186;
        unsafe {
            SendMessageW(self.hwnd, LB_RESETCONTENT, None, None);
            for item in items {
                let utf16: Vec<u16> = item.encode_utf16().chain(std::iter::once(0)).collect();
                SendMessageW(
                    self.hwnd,
                    LB_ADDSTRING,
                    None,
                    Some(LPARAM(utf16.as_ptr() as isize)),
                );
            }
            if let Some(index) = selected {
                SendMessageW(self.hwnd, LB_SETCURSEL, Some(WPARAM(index)), None);
            }
        }
    }

    /// ListBox: index of the selected item.
    pub fn list_box_selection(&self) -> Option<usize> {
        const LB_GETCURSEL: u32 = 0x0188;
        let index = unsafe { SendMessageW(self.hwnd, LB_GETCURSEL, None, None).0 };
        if index < 0 {
            None
        } else {
            Some(index as usize)
        }
    }

    /// CheckList: replaces items (all unchecked).
    pub fn set_list_items(&self, items: &[String]) {
        unsafe {
            SendMessageW(self.hwnd, LVM_DELETEALLITEMS, None, None);
            for (index, item) in items.iter().enumerate() {
                let mut utf16: Vec<u16> = item.encode_utf16().collect();
                utf16.push(0);
                let mut insert = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: index as i32,
                    pszText: windows::core::PWSTR(utf16.as_mut_ptr()),
                    ..Default::default()
                };
                SendMessageW(
                    self.hwnd,
                    LVM_INSERTITEMW,
                    None,
                    Some(LPARAM(&mut insert as *mut _ as isize)),
                );
            }
        }
    }

    /// CheckList: check/uncheck item `index`.
    pub fn set_list_checked(&self, index: usize, checked: bool) {
        unsafe {
            let mut item = LVITEMW {
                stateMask: LIST_VIEW_ITEM_STATE_FLAGS(0xF000), // LVIS_STATEIMAGEMASK
                state: LIST_VIEW_ITEM_STATE_FLAGS(if checked { 0x2000 } else { 0x1000 }),
                ..Default::default()
            };
            SendMessageW(
                self.hwnd,
                LVM_SETITEMSTATE,
                Some(WPARAM(index)),
                Some(LPARAM(&mut item as *mut _ as isize)),
            );
        }
    }

    /// CheckList: whether item `index` is checked.
    pub fn is_list_checked(&self, index: usize) -> bool {
        unsafe {
            let state = SendMessageW(
                self.hwnd,
                LVM_GETITEMSTATE,
                Some(WPARAM(index)),
                Some(LPARAM(0x2000)),
            );
            (state.0 as u32) & 0x2000 != 0
        }
    }

    /// CheckList: number of rows.
    pub fn list_len(&self) -> usize {
        unsafe { SendMessageW(self.hwnd, LVM_GETITEMCOUNT, None, None).0 as usize }
    }

    /// Progress: `Some(0..=100)` sets a position, `None` switches to marquee.
    pub fn set_progress(&self, percent: Option<u32>) {
        // The window owns the value and paints the bar; this is only kept
        // for callers that talk to a handle directly.
        let _ = (self.hwnd, percent);
    }
}

pub(crate) fn class_of(kind: Kind) -> PCWSTR {
    match kind {
        Kind::Label | Kind::Picture | Kind::Progress => windows::core::w!("STATIC"),
        Kind::Button | Kind::CheckBox | Kind::RadioButton | Kind::GroupBox => {
            windows::core::w!("BUTTON")
        }
        Kind::SingleLine | Kind::MultiLine | Kind::ReadOnly | Kind::ReadOnlyLine => {
            windows::core::w!("EDIT")
        }
        Kind::ComboBox => windows::core::w!("COMBOBOX"),
        Kind::ListBox => windows::core::w!("LISTBOX"),
        Kind::CheckList => windows::core::w!("SysListView32"),
        Kind::Hyperlink => windows::core::w!("SysLink"),
    }
}

pub(crate) fn style_of(
    kind: Kind,
) -> (
    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
    u32,
) {
    use windows::Win32::UI::Controls::LVS_NOCOLUMNHEADER;
    use windows::Win32::UI::Controls::LVS_REPORT;
    use windows::Win32::UI::WindowsAndMessaging::{
        BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_GROUPBOX, BS_OWNERDRAW, CBS_DROPDOWNLIST,
        ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, ES_WANTRETURN, LBS_NOTIFY,
        WINDOW_EX_STYLE,
    };
    let child = (WS_CHILD | WS_VISIBLE | WS_TABSTOP).0;
    match kind {
        Kind::Label => (WINDOW_EX_STYLE(0), child),
        // Owner-drawn so the accent/secondary styles come from the theme.
        Kind::Button => (
            WINDOW_EX_STYLE(0),
            (WS_CHILD | WS_VISIBLE).0 | BS_OWNERDRAW as u32,
        ),
        Kind::CheckBox => (WINDOW_EX_STYLE(0), child | BS_AUTOCHECKBOX as u32),
        Kind::RadioButton => (WINDOW_EX_STYLE(0), child | BS_AUTORADIOBUTTON as u32),
        Kind::GroupBox => (WINDOW_EX_STYLE(0), child | BS_GROUPBOX as u32),
        Kind::SingleLine => (WS_EX_CLIENTEDGE, child | ES_AUTOHSCROLL as u32),
        Kind::MultiLine => (
            WS_EX_CLIENTEDGE,
            child
                | ES_MULTILINE as u32
                | ES_AUTOVSCROLL as u32
                | ES_WANTRETURN as u32
                | WS_VSCROLL.0
                | WS_BORDER.0,
        ),
        Kind::ReadOnly => (
            WS_EX_CLIENTEDGE,
            child
                | ES_MULTILINE as u32
                | ES_AUTOVSCROLL as u32
                | ES_READONLY as u32
                | WS_VSCROLL.0
                | WS_BORDER.0,
        ),
        Kind::ReadOnlyLine => (
            WS_EX_CLIENTEDGE,
            child | ES_AUTOHSCROLL as u32 | ES_READONLY as u32,
        ),
        Kind::ComboBox => (WINDOW_EX_STYLE(0), child | CBS_DROPDOWNLIST as u32),
        Kind::ListBox => (
            WS_EX_CLIENTEDGE,
            child | WS_VSCROLL.0 | LBS_NOTIFY as u32 | WS_BORDER.0,
        ),
        Kind::CheckList => (
            WS_EX_CLIENTEDGE,
            child | LVS_REPORT | LVS_NOCOLUMNHEADER | WS_VSCROLL.0,
        ),
        // Drawn by the window (WM_DRAWITEM); not focusable.
        Kind::Progress => ((WINDOW_EX_STYLE(0)), (WS_CHILD | WS_VISIBLE).0 | 0x0D),
        Kind::Hyperlink => (WINDOW_EX_STYLE(0), child),
        // SS_BITMAP (0x0E) + WS_CHILD/VISIBLE; no WS_TABSTOP for pictures.
        Kind::Picture => (WINDOW_EX_STYLE(0), (WS_CHILD | WS_VISIBLE).0 | 0x0E),
    }
}

/// Creates the native control and returns the bookkeeping record.
#[allow(clippy::too_many_arguments)]
pub(crate) fn create(
    id: ControlId,
    kind: Kind,
    text: &str,
    rect: crate::controls::Rect,
    dpi: u32,
    parent: HWND,
    font: windows::Win32::Graphics::Gdi::HFONT,
    localized: Option<StrKey>,
    role: Role,
) -> windows::core::Result<Control> {
    let (ex, style) = style_of(kind);
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            class_of(kind),
            PCWSTR(utf16.as_ptr()),
            WINDOW_STYLE(style),
            crate::window::px(rect.x, dpi),
            crate::window::px(rect.y, dpi),
            crate::window::px(rect.w, dpi).max(10),
            crate::window::px(rect.h, dpi).max(10),
            Some(parent),
            Some(HMENU(id.0 as isize as *mut core::ffi::c_void)),
            None,
            None,
        )?
    };
    let _ = HMENU::default();
    unsafe {
        SendMessageW(
            hwnd,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        );
    }
    if kind == Kind::CheckList {
        unsafe {
            // LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER
            SendMessageW(
                hwnd,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                Some(WPARAM(0x0004 | 0x0020 | 0x00010000)),
                Some(LPARAM((0x0004 | 0x0020 | 0x00010000) as isize)),
            );
            let mut column = LVCOLUMNW {
                iSubItem: 0,
                ..Default::default()
            };
            SendMessageW(
                hwnd,
                LVM_INSERTCOLUMNW,
                Some(WPARAM(0)),
                Some(LPARAM(&mut column as *mut _ as isize)),
            );
        }
    }
    Ok(Control {
        id,
        kind,
        hwnd,
        localized,
        logical_rect: rect,
        role,
    })
}

/// Re-positions one control to its logical rect at the given DPI.
pub(crate) fn reposition(control: &Control, dpi: u32) {
    unsafe {
        let rect = &control.logical_rect;
        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
            control.hwnd,
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOP),
            crate::window::px(rect.x, dpi),
            crate::window::px(rect.y, dpi),
            crate::window::px(rect.w, dpi).max(10),
            crate::window::px(rect.h, dpi).max(10),
            windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER.0
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE.0,
            ),
        );
        if control.kind == Kind::CheckList {
            // One full-width column; the checkbox sits inside it.
            SendMessageW(
                control.hwnd,
                LVM_SETCOLUMNWIDTH,
                Some(WPARAM(0)),
                Some(LPARAM(
                    (crate::window::px(rect.w, dpi) - 26).max(40) as isize
                )),
            );
        }
    }
}

impl ControlHandle {
    /// Picture only: loads a JPEG/PNG from disk through GDI+ and installs
    /// it into the static control (STM_SETIMAGE). Fails quietly when the
    /// file is missing — an About page without its QR still works.
    ///
    /// `unsafe` invariants: the UTF-16 path is NUL-terminated and alive for
    /// the call; GDI+ is initialized once per process by `gdiplus_init`.
    pub fn set_picture_file(&self, path: &std::path::Path) {
        const STM_SETIMAGE: u32 = 0x0172;
        const IMAGE_BITMAP: usize = 0;
        unsafe {
            gdiplus_init();
            let utf16: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let mut image: *mut windows::Win32::Graphics::GdiPlus::GpImage = std::ptr::null_mut();
            let status = windows::Win32::Graphics::GdiPlus::GdipLoadImageFromFile(
                PCWSTR(utf16.as_ptr()),
                &mut image,
            );
            if status != windows::Win32::Graphics::GdiPlus::Status(0) || image.is_null() {
                return;
            }
            let mut hbitmap = windows::Win32::Graphics::Gdi::HBITMAP::default();
            let status = windows::Win32::Graphics::GdiPlus::GdipCreateHBITMAPFromBitmap(
                image.cast(),
                &mut hbitmap,
                0x00FFFFFF,
            );
            let _ = windows::Win32::Graphics::GdiPlus::GdipDisposeImage(image);
            if status != windows::Win32::Graphics::GdiPlus::Status(0) {
                return;
            }
            SendMessageW(
                self.hwnd,
                STM_SETIMAGE,
                Some(WPARAM(IMAGE_BITMAP)),
                Some(LPARAM(hbitmap.0 as isize)),
            );
        }
    }
}

/// Initializes GDI+ once per process (token intentionally leaked: it lives
/// as long as the process).
fn gdiplus_init() {
    use std::sync::Once;
    static INIT: Once = Once::new();
    INIT.call_once(|| unsafe {
        let mut token = 0usize;
        let input = windows::Win32::Graphics::GdiPlus::GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let _ = windows::Win32::Graphics::GdiPlus::GdiplusStartup(
            &mut token,
            &input,
            std::ptr::null_mut(),
        );
    });
}
