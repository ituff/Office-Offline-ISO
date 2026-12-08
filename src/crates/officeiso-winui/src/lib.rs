//! Thin wrapper over native Win32 UI (DESIGN 10.1): windows, native
//! controls, column layout, custom chrome, DPI scaling, the tri-lingual
//! string table and background-task delivery.
//!
//! Every `unsafe` block wraps Win32 calls whose parameters are owned by
//! the call; app code never touches raw handles except through these
//! wrappers.

pub mod controls;
pub mod icon;
pub mod strings;
pub mod sysinfo;
pub mod theme;
pub mod window;

pub use controls::{ControlHandle, ControlId, Kind, Place, Rect};
pub use strings::{StrKey, Strings};
pub use theme::Role;
pub use window::{Chrome, TaskEvent, Window, run_message_loop};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::PCWSTR;

/// Shows a modal error dialog with an OK button. Blocks until dismissed.
pub fn show_error_dialog(title: &str, text: &str) {
    let title_utf16: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let text_utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        // A null window handle makes the dialog task-modal and owned by the
        // active desktop; the UTF-16 buffers stay alive for the call.
        MessageBoxW(
            None,
            PCWSTR(text_utf16.as_ptr()),
            PCWSTR(title_utf16.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Opens a URL or a file with the system default handler (ShellExecute).
/// Returns false when the launch failed.
///
/// `unsafe` invariant: both UTF-16 strings are NUL-terminated and alive for
/// the duration of the call.
pub fn open_external(target: &str) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let target_utf16: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(target_utf16.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value > 32 on success.
    result.0 as isize > 32
}

/// Copies text to the clipboard (SHA-256 values, log snippets).
pub fn copy_text(owner: HWND, text: &str) {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let bytes = utf16.len() * 2;
        if let Ok(handle) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let pointer = GlobalLock(handle);
            if !pointer.is_null() {
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), pointer as *mut u16, utf16.len());
                let _ = GlobalUnlock(handle);
                let _ = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(handle.0)));
            }
        }
        let _ = CloseClipboard();
    }
    let _ = HGLOBAL::default();
}

/// The project URL shown on the About page (DESIGN 9.9).
pub const PROJECT_URL: &str = "https://github.com/ituff/Office-Offline-ISO";

#[cfg(test)]
mod tests {
    #[test]
    fn reexports_compile() {
        use crate::{
            Chrome, ControlHandle, ControlId, Kind, Place, Rect, Role, StrKey, Strings, TaskEvent,
            Window, run_message_loop,
        };
        let _ = std::mem::size_of::<(
            ControlHandle,
            ControlId,
            Kind,
            Place,
            Rect,
            StrKey,
            Strings,
            TaskEvent,
            Window,
            Chrome,
            Role,
        )>();
        let _: fn() = run_message_loop;
    }

    #[test]
    fn error_dialog_api_compiles() {
        let f: fn(&str, &str) = super::show_error_dialog;
        let _ = f as fn(&str, &str);
    }
}
