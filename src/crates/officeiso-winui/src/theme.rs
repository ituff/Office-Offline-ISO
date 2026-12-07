//! Visual theme for the native UI: palette, spacing, font sizes and the
//! GDI resources derived from them.
//!
//! Everything is expressed in logical pixels (96 DPI); the window scales
//! positions by the current DPI. Colors are `COLORREF` (`0x00BBGGRR`), so
//! the helpers below take ordinary RGB and swap the bytes.

use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, FONT_CHARSET, FONT_CLIP_PRECISION,
    FONT_OUTPUT_PRECISION, FONT_QUALITY, HBRUSH, HFONT,
};
use windows::core::PCWSTR;

/// `COLORREF` from ordinary RGB bytes.
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

// Palette (light theme only; the tools are a fixed light design).
pub const BG: u32 = rgb(0xF4, 0xF5, 0xF7);
pub const SURFACE: u32 = rgb(0xFF, 0xFF, 0xFF);
pub const SURFACE_ALT: u32 = rgb(0xF9, 0xFA, 0xFB);
pub const BORDER: u32 = rgb(0xE4, 0xE7, 0xEC);
pub const BORDER_STRONG: u32 = rgb(0xD0, 0xD5, 0xDD);
pub const TEXT: u32 = rgb(0x10, 0x18, 0x28);
pub const MUTED: u32 = rgb(0x66, 0x70, 0x85);
pub const FAINT: u32 = rgb(0x98, 0xA2, 0xB3);
pub const ACCENT: u32 = rgb(0x25, 0x63, 0xEB);
pub const ACCENT_DARK: u32 = rgb(0x1D, 0x4E, 0xD8);
pub const ACCENT_SOFT: u32 = rgb(0xEA, 0xF1, 0xFE);
pub const SUCCESS: u32 = rgb(0x06, 0x76, 0x47);
pub const SUCCESS_SOFT: u32 = rgb(0xEC, 0xFD, 0xF3);
pub const DANGER: u32 = rgb(0xB4, 0x23, 0x18);
pub const DANGER_SOFT: u32 = rgb(0xFE, 0xF3, 0xF2);

// Metrics (logical px).
pub const HEADER_H: i32 = 138;
pub const FOOTER_H: i32 = 76;
pub const PAGE_MARGIN: i32 = 24;
pub const CARD_PAD: i32 = 22;
pub const BUTTON_H: i32 = 34;
pub const BUTTON_W: i32 = 104;
pub const ROW_GAP: i32 = 10;
pub const RADIUS: i32 = 10;

/// A semantic text role: picks the font and color for a label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Body,
    Heading,
    Subheading,
    Muted,
    Small,
    Success,
    Danger,
    Mono,
    Link,
}

impl Role {
    pub fn color(self) -> u32 {
        match self {
            Role::Body | Role::Heading | Role::Subheading | Role::Mono => TEXT,
            Role::Muted | Role::Small => MUTED,
            Role::Success => SUCCESS,
            Role::Danger => DANGER,
            Role::Link => ACCENT,
        }
    }
}

/// The font set for one DPI. Recreated on DPI change.
pub struct Fonts {
    pub display: HFONT,
    pub h2: HFONT,
    pub body: HFONT,
    pub body_bold: HFONT,
    pub small: HFONT,
    pub mono: HFONT,
    pub dpi: u32,
}

impl Fonts {
    pub fn create(dpi: u32) -> Fonts {
        Fonts {
            display: font(-26, 600, dpi, "Segoe UI"),
            h2: font(-17, 600, dpi, "Segoe UI"),
            body: font(-14, 400, dpi, "Segoe UI"),
            body_bold: font(-14, 600, dpi, "Segoe UI"),
            small: font(-12, 400, dpi, "Segoe UI"),
            mono: font(-13, 400, dpi, "Consolas"),
            dpi,
        }
    }

    pub fn for_role(&self, role: Role) -> HFONT {
        match role {
            Role::Heading => self.h2,
            Role::Subheading => self.body_bold,
            Role::Small => self.small,
            Role::Mono => self.mono,
            _ => self.body,
        }
    }

    /// Frees every font. Called on DPI change and window destruction.
    pub fn destroy(&self) {
        for handle in [
            self.display,
            self.h2,
            self.body,
            self.body_bold,
            self.small,
            self.mono,
        ] {
            if !handle.is_invalid() {
                unsafe {
                    let _ = DeleteObject(handle.into());
                }
            }
        }
    }
}

/// Creates one font at `dpi`. `pt` is the negative cell height in points.
fn font(pt: i32, weight: i32, dpi: u32, face: &str) -> HFONT {
    let height = (pt * dpi as i32) / 96;
    let face: Vec<u16> = face.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,                        // italic
            0,                        // underline
            0,                        // strikeout
            FONT_CHARSET(1),          // DEFAULT_CHARSET
            FONT_OUTPUT_PRECISION(0), // OUT_DEFAULT_PRECIS
            FONT_CLIP_PRECISION(0),   // CLIP_DEFAULT_PRECIS
            FONT_QUALITY(5),          // CLEARTYPE_QUALITY
            0,                        // DEFAULT_PITCH
            PCWSTR(face.as_ptr()),
        )
    }
}

/// A solid brush that lives as long as the process (a handful of them).
pub fn brush(color: u32) -> HBRUSH {
    // One cached brush per palette color: GDI brushes are cheap but the
    // paint path runs on every resize, so avoid create/destroy churn.
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<HashMap<u32, isize>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().expect("brush cache");
    if let Some(raw) = guard.get(&color) {
        return HBRUSH(*raw as *mut core::ffi::c_void);
    }
    let created = unsafe { CreateSolidBrush(windows::Win32::Foundation::COLORREF(color)) };
    guard.insert(color, created.0 as isize);
    created
}
