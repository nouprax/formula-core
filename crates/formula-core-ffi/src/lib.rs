//! Stable C ABI over `formula-core`. The matching header is `include/formula_core.h`.
//!
//! Ownership: `fc_render_latex` returns a heap-allocated `FcDisplayList` that
//! the caller must release with `fc_display_list_free`. Error messages are
//! stored per thread and stay valid until the next `fc_*` call on that thread.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::ptr;

use formula_core::{DisplayList, Item, RenderOptions, Style};

/// Opaque handle to a laid-out formula.
pub struct FcDisplayList(DisplayList);

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcStatus {
    Ok = 0,
    InvalidArgument = 1,
    ParseError = 2,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcStyle {
    Text = 0,
    Display = 1,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FcMetrics {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub ink_left: f32,
    pub ink_right: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcItemKind {
    Glyph = 0,
    Rule = 1,
}

/// One display-list item. For glyphs, `x`/`y` is the baseline origin and
/// `width`/`height` are zero. For rules, `x`/`y` is the top-left corner and
/// the glyph fields are zero.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FcItem {
    pub kind: FcItemKind,
    pub font: u16,
    pub glyph_id: u16,
    pub codepoint: u32,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
}

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

fn set_error(msg: String) {
    let msg = CString::new(msg).unwrap_or_else(|_| c"error message contained NUL".into());
    LAST_ERROR.with(|e| *e.borrow_mut() = Some(msg));
}

fn clear_error() {
    LAST_ERROR.with(|e| *e.borrow_mut() = None);
}

#[unsafe(no_mangle)]
pub extern "C" fn fc_ir_version() -> u32 {
    formula_core::IR_VERSION
}

/// The bundled math font (OpenType data). Renderers load it to draw the
/// glyph ids in a display list. The data is static and must not be freed.
///
/// # Safety
/// `len` must be NULL or a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_bundled_font_data(len: *mut usize) -> *const u8 {
    let data = formula_core::BUNDLED_FONT_DATA;
    // SAFETY: caller contract.
    if let Some(len) = unsafe { len.as_mut() } {
        *len = data.len();
    }
    data.as_ptr()
}

/// Returns the last error message on this thread, or NULL if there is none.
#[unsafe(no_mangle)]
pub extern "C" fn fc_last_error_message() -> *const c_char {
    LAST_ERROR.with(|e| e.borrow().as_ref().map_or(ptr::null(), |s| s.as_ptr()))
}

/// Parses and lays out `latex` (NUL-terminated UTF-8).
///
/// # Safety
/// `latex` must be a valid NUL-terminated string and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_latex(
    latex: *const c_char,
    style: FcStyle,
    out: *mut *mut FcDisplayList,
) -> FcStatus {
    clear_error();
    if latex.is_null() || out.is_null() {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    }
    // SAFETY: checked non-null above; validity is the caller's contract.
    let (src, out) = unsafe { (CStr::from_ptr(latex), &mut *out) };
    *out = ptr::null_mut();
    let Ok(src) = src.to_str() else {
        set_error("input is not valid UTF-8".into());
        return FcStatus::InvalidArgument;
    };
    let options = RenderOptions {
        style: match style {
            FcStyle::Text => Style::Text,
            FcStyle::Display => Style::Display,
        },
    };
    match formula_core::render_latex(src, formula_core::bundled_font(), &options) {
        Ok(dl) => {
            *out = Box::into_raw(Box::new(FcDisplayList(dl)));
            FcStatus::Ok
        }
        Err(e) => {
            set_error(e.to_string());
            FcStatus::ParseError
        }
    }
}

/// # Safety
/// `dl` must be NULL or a pointer returned by `fc_render_latex` that has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_free(dl: *mut FcDisplayList) {
    if !dl.is_null() {
        // SAFETY: allocated by Box::into_raw in fc_render_latex.
        drop(unsafe { Box::from_raw(dl) });
    }
}

/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_metrics(dl: *const FcDisplayList) -> FcMetrics {
    // SAFETY: caller contract.
    let Some(FcDisplayList(dl)) = (unsafe { dl.as_ref() }) else {
        return FcMetrics::default();
    };
    FcMetrics {
        width: dl.width,
        ascent: dl.ascent,
        descent: dl.descent,
        ink_left: dl.ink_left,
        ink_right: dl.ink_right,
    }
}

/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_item_count(dl: *const FcDisplayList) -> usize {
    // SAFETY: caller contract.
    unsafe { dl.as_ref() }.map_or(0, |d| d.0.items.len())
}

/// Copies item `index` into `out`. Returns false if `index` is out of range.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_item(
    dl: *const FcDisplayList,
    index: usize,
    out: *mut FcItem,
) -> bool {
    // SAFETY: caller contract.
    let (Some(FcDisplayList(dl)), Some(out)) = (unsafe { dl.as_ref() }, unsafe { out.as_mut() })
    else {
        return false;
    };
    let Some(item) = dl.items.get(index) else {
        return false;
    };
    *out = match item {
        Item::Glyph(g) => FcItem {
            kind: FcItemKind::Glyph,
            font: g.font,
            glyph_id: g.glyph_id,
            codepoint: g.codepoint.into(),
            x: g.x,
            y: g.y,
            scale: g.scale,
            width: 0.0,
            height: 0.0,
        },
        Item::Rule(r) => FcItem {
            kind: FcItemKind::Rule,
            font: 0,
            glyph_id: 0,
            codepoint: 0,
            x: r.x,
            y: r.y,
            scale: 0.0,
            width: r.width,
            height: r.height,
        },
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        unsafe {
            let mut dl = ptr::null_mut();
            let st = fc_render_latex(c"\\frac{a}{b}".as_ptr(), FcStyle::Display, &mut dl);
            assert_eq!(st, FcStatus::Ok);
            assert!(fc_last_error_message().is_null());
            let n = fc_display_list_item_count(dl);
            assert_eq!(n, 3);
            let mut item = std::mem::zeroed::<FcItem>();
            assert!(fc_display_list_item(dl, 0, &mut item));
            assert_eq!(item.kind, FcItemKind::Rule);
            assert!(!fc_display_list_item(dl, n, &mut item));
            let m = fc_display_list_metrics(dl);
            assert!(m.width > 0.0);
            assert!(m.ink_left <= 0.0 && m.ink_right >= m.width);
            let mut len = 0;
            let data = fc_bundled_font_data(&mut len);
            assert!(len > 100_000);
            assert_eq!(std::slice::from_raw_parts(data, 4), b"OTTO");
            fc_display_list_free(dl);
        }
    }

    #[test]
    fn reports_parse_errors() {
        unsafe {
            let mut dl = ptr::null_mut();
            let st = fc_render_latex(c"\\nope".as_ptr(), FcStyle::Text, &mut dl);
            assert_eq!(st, FcStatus::ParseError);
            assert!(dl.is_null());
            let msg = CStr::from_ptr(fc_last_error_message()).to_str().unwrap();
            assert!(msg.contains("unknown command"));
        }
    }
}
