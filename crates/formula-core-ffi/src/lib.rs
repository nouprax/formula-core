//! Stable C ABI over `formula-core`. The matching header is `include/formula_core.h`.
//!
//! Ownership: `fc_render_latex` returns a heap-allocated `FcDisplayList` that
//! the caller must release with `fc_display_list_free`. Error messages are
//! stored per thread and stay valid until the next `fc_*` call on that thread.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::ptr;

use formula_core::{DisplayList, Item, Overflow, RenderOptions, Style};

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

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcOverflow {
    /// Break a formula wider than `max_width` into lines (TeXbook ch. 19).
    Linebreak = 0,
    /// Scale it down to fit.
    Scale = 1,
    /// Leave it as it is (the host may scroll it).
    Overflow = 2,
}

/// Render options. `max_width` is in em; zero or less means unlimited.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FcRenderOptions {
    pub style: FcStyle,
    pub max_width: f32,
    pub overflow: FcOverflow,
}

/// Several draw lists: the segments of an in-line formula.
pub struct FcSegments(Vec<(FcDisplayList, i32, f32)>);

fn to_options(options: *const FcRenderOptions) -> RenderOptions {
    // SAFETY: caller contract (NULL or a valid pointer).
    let Some(o) = (unsafe { options.as_ref() }) else {
        return RenderOptions::default();
    };
    RenderOptions {
        style: match o.style {
            FcStyle::Text => Style::Text,
            FcStyle::Display => Style::Display,
        },
        max_width: (o.max_width > 0.0).then_some(o.max_width),
        overflow: match o.overflow {
            FcOverflow::Linebreak => Overflow::Linebreak,
            FcOverflow::Scale => Overflow::Scale,
            FcOverflow::Overflow => Overflow::Overflow,
        },
    }
}

/// Checks the arguments and returns the source text.
///
/// # Safety
/// `latex` must be NULL or a valid NUL-terminated string.
unsafe fn source<'a>(latex: *const c_char) -> Result<&'a str, FcStatus> {
    if latex.is_null() {
        set_error("null argument".into());
        return Err(FcStatus::InvalidArgument);
    }
    // SAFETY: checked non-null; validity is the caller's contract.
    unsafe { CStr::from_ptr(latex) }.to_str().map_err(|_| {
        set_error("input is not valid UTF-8".into());
        FcStatus::InvalidArgument
    })
}

/// Parses and lays out `latex` (NUL-terminated UTF-8). `options` may be NULL
/// for in-line style without a width limit.
///
/// # Safety
/// `latex` must be a valid NUL-terminated string, `options` NULL or valid,
/// and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_latex(
    latex: *const c_char,
    options: *const FcRenderOptions,
    out: *mut *mut FcDisplayList,
) -> FcStatus {
    clear_error();
    // SAFETY: caller contract.
    let Some(out) = (unsafe { out.as_mut() }) else {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    };
    *out = ptr::null_mut();
    // SAFETY: caller contract.
    let src = match unsafe { source(latex) } {
        Ok(src) => src,
        Err(status) => return status,
    };
    match formula_core::render_latex(src, formula_core::bundled_font(), &to_options(options)) {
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

/// Cuts an in-line formula where TeX allows a line break, for the host's
/// text engine to wrap. Release the result with `fc_segments_free`.
///
/// # Safety
/// As for `fc_render_latex`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_latex_segments(
    latex: *const c_char,
    options: *const FcRenderOptions,
    out: *mut *mut FcSegments,
) -> FcStatus {
    clear_error();
    // SAFETY: caller contract.
    let Some(out) = (unsafe { out.as_mut() }) else {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    };
    *out = ptr::null_mut();
    // SAFETY: caller contract.
    let src = match unsafe { source(latex) } {
        Ok(src) => src,
        Err(status) => return status,
    };
    match formula_core::render_latex_segments(
        src,
        formula_core::bundled_font(),
        &to_options(options),
    ) {
        Ok(segments) => {
            let segments = segments
                .into_iter()
                .map(|s| (FcDisplayList(s.list), s.penalty, s.glue_after))
                .collect();
            *out = Box::into_raw(Box::new(FcSegments(segments)));
            FcStatus::Ok
        }
        Err(e) => {
            set_error(e.to_string());
            FcStatus::ParseError
        }
    }
}

/// # Safety
/// `segments` must be a live segment list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_count(segments: *const FcSegments) -> usize {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }.map_or(0, |s| s.0.len())
}

/// The draw list of segment `index`, owned by `segments` (do not free it),
/// or NULL if out of range.
///
/// # Safety
/// `segments` must be a live segment list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_list(
    segments: *const FcSegments,
    index: usize,
) -> *const FcDisplayList {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .map_or(ptr::null(), |(list, ..)| list as *const FcDisplayList)
}

/// The penalty for breaking after segment `index` (TeX's scale: 10000 never,
/// -10000 always), or 10000 if out of range.
///
/// # Safety
/// `segments` must be a live segment list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_penalty(segments: *const FcSegments, index: usize) -> i32 {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .map_or(10000, |(_, penalty, _)| *penalty)
}

/// The space (em) between segment `index` and the next: keep it when the
/// next segment follows on the same line, drop it at a line break there.
/// 0 for the last segment or if out of range.
///
/// # Safety
/// `segments` must be a live segment list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_glue_after(segments: *const FcSegments, index: usize) -> f32 {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .map_or(0.0, |(.., glue)| *glue)
}

/// # Safety
/// `segments` must be NULL or a pointer from `fc_render_latex_segments` that
/// has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_free(segments: *mut FcSegments) {
    if !segments.is_null() {
        // SAFETY: allocated by Box::into_raw in fc_render_latex_segments.
        drop(unsafe { Box::from_raw(segments) });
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
            let display = FcRenderOptions {
                style: FcStyle::Display,
                max_width: 0.0,
                overflow: FcOverflow::Linebreak,
            };
            let st = fc_render_latex(c"\\frac{a}{b}".as_ptr(), &display, &mut dl);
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
            let st = fc_render_latex(c"\\nope".as_ptr(), ptr::null(), &mut dl);
            assert_eq!(st, FcStatus::ParseError);
            assert!(dl.is_null());
            let msg = CStr::from_ptr(fc_last_error_message()).to_str().unwrap();
            assert!(msg.contains("unknown command"));
        }
    }

    #[test]
    fn segments_and_line_breaking() {
        unsafe {
            let mut segs = ptr::null_mut();
            let st = fc_render_latex_segments(c"a+b=c".as_ptr(), ptr::null(), &mut segs);
            assert_eq!(st, FcStatus::Ok);
            assert_eq!(fc_segments_count(segs), 3);
            let penalties: Vec<i32> = (0..3).map(|i| fc_segments_penalty(segs, i)).collect();
            assert_eq!(penalties, [700, 500, 10000]);
            assert!(fc_draw_list_ok(fc_segments_list(segs, 0)));
            assert!(fc_segments_glue_after(segs, 0) > 0.0);
            assert_eq!(fc_segments_glue_after(segs, 2), 0.0);
            assert_eq!(fc_segments_glue_after(segs, 3), 0.0);
            assert!(fc_segments_list(segs, 3).is_null());
            fc_segments_free(segs);

            // A narrow display is broken into lines, so it is taller.
            let mut one = ptr::null_mut();
            let mut two = ptr::null_mut();
            let src = c"a = b + c + d + e + f".as_ptr();
            let wide = FcRenderOptions {
                style: FcStyle::Display,
                max_width: 0.0,
                overflow: FcOverflow::Linebreak,
            };
            let narrow = FcRenderOptions {
                max_width: 4.0,
                ..wide
            };
            assert_eq!(fc_render_latex(src, &wide, &mut one), FcStatus::Ok);
            assert_eq!(fc_render_latex(src, &narrow, &mut two), FcStatus::Ok);
            let (m1, m2) = (fc_display_list_metrics(one), fc_display_list_metrics(two));
            assert!(m2.width < m1.width && m2.descent > m1.descent);
            fc_display_list_free(one);
            fc_display_list_free(two);
        }
    }

    unsafe fn fc_draw_list_ok(list: *const FcDisplayList) -> bool {
        // SAFETY: caller passes a live list.
        !list.is_null() && unsafe { fc_display_list_metrics(list) }.width > 0.0
    }
}
