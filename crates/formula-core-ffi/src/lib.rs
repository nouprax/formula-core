//! Stable C ABI over `formula-core`. The matching header is `include/formula_core.h`.
//!
//! Ownership: `fc_render_latex` returns a heap-allocated `FcDisplayList` that
//! the caller must release with `fc_display_list_free`. Error messages are
//! stored per thread and stay valid until the next `fc_*` call on that thread.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::ptr;

use formula_core::{
    DisplayList, Error, GlyphOutlines, Item, Overflow, PackedList, PathCmd, Paths, RenderOptions,
    Style, TagMode, TagSide,
};

/// Opaque handle to a laid-out formula. Keeps C copies of the strings of
/// its tags and links, which accessors hand out.
#[derive(Debug)]
pub struct FcDisplayList {
    list: DisplayList,
    /// Per tag: text, reference, label.
    tags: Vec<(CString, CString, Option<CString>)>,
    links: Vec<CString>,
    /// The list as runs and flat arrays, which the `fc_display_list_run`
    /// family points into.
    packed: PackedList,
    /// The formula's alt text (the whole formula's, for a segment).
    alt: CString,
}

/// A C copy of `s`; NUL bytes, which C strings cannot hold, are dropped.
fn c_string(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

impl FcDisplayList {
    fn new(list: DisplayList, latex: &str) -> Self {
        let tags = list
            .tags
            .iter()
            .map(|t| {
                (
                    c_string(&t.text),
                    c_string(&t.reference),
                    t.label.as_deref().map(c_string),
                )
            })
            .collect();
        let links = list.links.iter().map(|l| c_string(&l.label)).collect();
        let packed = PackedList::new(&list);
        FcDisplayList {
            list,
            tags,
            links,
            packed,
            alt: c_string(&formula_core::alt_text(latex)),
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcStatus {
    Ok = 0,
    InvalidArgument = 1,
    ParseError = 2,
    /// `fc_render_document`: a `\label` defined twice.
    DuplicateLabel = 3,
    /// `fc_render_latex_recover`, `fc_render_document` with the `noerrors`
    /// package: the formula has an error, and its list shows its source
    /// (the error message is `fc_last_error_message`, or
    /// `fc_document_error`).
    Recovered = 4,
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
    /// A filled outline: its bounding box is in `x`, `y`, `width`,
    /// `height`; its commands come from `fc_display_list_item_path_command`.
    Path = 2,
}

/// What a path command does.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcPathVerb {
    MoveTo = 0,
    LineTo = 1,
    /// A quadratic curve: control point `(x1, y1)`, end `(x, y)`.
    QuadTo = 2,
    /// A cubic curve: control points `(x1, y1)`, `(x2, y2)`, end `(x, y)`.
    CubicTo = 3,
    Close = 4,
}

/// One command of a path item, in em like the rest of the list.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FcPathCommand {
    pub verb: FcPathVerb,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub x: f32,
    pub y: f32,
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

/// An sRGB color with alpha (255 is opaque).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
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

/// Which displays get automatic equation numbers.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcTagMode {
    /// Only explicit `\tag`s.
    None = 0,
    /// The unstarred amsmath environments.
    Ams = 1,
    /// Also every display without an environment.
    All = 2,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcTagSide {
    Right = 0,
    Left = 1,
}

/// A label defined elsewhere, and what `\ref` shows for it.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcLabel {
    pub name: *const c_char,
    pub reference: *const c_char,
}

/// Render options. `max_width` is in em; zero or less means unlimited.
/// `labels` points to `label_count` labels, or is NULL.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcRenderOptions {
    pub style: FcStyle,
    pub max_width: f32,
    pub overflow: FcOverflow,
    pub tags: FcTagMode,
    pub tag_side: FcTagSide,
    pub equation_counter: u32,
    pub labels: *const FcLabel,
    pub label_count: usize,
    /// `package_count` names (NUL-terminated UTF-8) of packages to load
    /// beyond the default ones, as MathJax's `packages` (`"physics"`), or
    /// NULL.
    pub packages: *const *const c_char,
    pub package_count: usize,
    /// `package_option_count` package options, or NULL.
    pub package_options: *const FcPackageOption,
    pub package_option_count: usize,
}

/// An option of a package (MathJax's configuration block named after it):
/// e.g. `physics`, `arrowdel`, `true`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcPackageOption {
    pub package: *const c_char,
    pub key: *const c_char,
    pub value: *const c_char,
}

/// An equation number or tag. The strings are owned by the display list.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcTag {
    pub text: *const c_char,
    pub reference: *const c_char,
    /// NULL if the equation has no `\label`.
    pub label: *const c_char,
    pub has_number: bool,
    pub number: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
}

/// A `\ref` or `\eqref` area; `(x, y)` is its top-left corner. The label
/// is owned by the display list.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcLink {
    pub label: *const c_char,
    pub defined: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Several draw lists: the segments of an in-line formula.
#[derive(Debug)]
pub struct FcSegments(Vec<(FcDisplayList, i32, f32, Option<FcDisplayList>)>);

/// Reads the options.
///
/// # Safety
/// `options` must be NULL or valid, its `labels` NULL or `label_count` valid
/// entries of NUL-terminated strings.
unsafe fn to_options(options: *const FcRenderOptions) -> Result<RenderOptions, FcStatus> {
    // SAFETY: caller contract (NULL or a valid pointer).
    let Some(o) = (unsafe { options.as_ref() }) else {
        return Ok(RenderOptions::default());
    };
    let mut labels = std::collections::BTreeMap::new();
    if !o.labels.is_null() {
        // SAFETY: caller contract.
        for label in unsafe { std::slice::from_raw_parts(o.labels, o.label_count) } {
            // SAFETY: caller contract.
            let (name, reference) = unsafe { (source(label.name)?, source(label.reference)?) };
            labels.insert(name.to_string(), reference.to_string());
        }
    }
    let mut packages = Vec::new();
    if !o.packages.is_null() {
        // SAFETY: caller contract.
        for &name in unsafe { std::slice::from_raw_parts(o.packages, o.package_count) } {
            // SAFETY: caller contract.
            packages.push(unsafe { source(name)? }.to_string());
        }
    }
    let mut package_options =
        std::collections::BTreeMap::<String, std::collections::BTreeMap<String, String>>::new();
    if !o.package_options.is_null() {
        // SAFETY: caller contract.
        let options =
            unsafe { std::slice::from_raw_parts(o.package_options, o.package_option_count) };
        for option in options {
            // SAFETY: caller contract.
            let (package, key, value) = unsafe {
                (
                    source(option.package)?,
                    source(option.key)?,
                    source(option.value)?,
                )
            };
            package_options
                .entry(package.to_string())
                .or_default()
                .insert(key.to_string(), value.to_string());
        }
    }
    Ok(RenderOptions {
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
        tags: match o.tags {
            FcTagMode::None => TagMode::None,
            FcTagMode::Ams => TagMode::Ams,
            FcTagMode::All => TagMode::All,
        },
        tag_side: match o.tag_side {
            FcTagSide::Right => TagSide::Right,
            FcTagSide::Left => TagSide::Left,
        },
        equation_counter: o.equation_counter,
        labels,
        packages,
        package_options,
    })
}

fn status(e: &Error) -> FcStatus {
    match e {
        Error::DuplicateLabel(_) => FcStatus::DuplicateLabel,
        Error::Options(_) => FcStatus::InvalidArgument,
        _ => FcStatus::ParseError,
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
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(status) => return status,
    };
    match formula_core::render_latex(src, &formula_core::bundled_font(), &options) {
        Ok(dl) => {
            *out = Box::into_raw(Box::new(FcDisplayList::new(dl, src)));
            FcStatus::Ok
        }
        Err(e) => {
            set_error(e.to_string());
            status(&e)
        }
    }
}

/// `fc_render_latex`, and with the `noerrors` package loaded
/// (`options.packages`), a formula with an error is laid out as its source
/// (red on yellow, as MathJax's noerrors shows it): the status is then
/// `Recovered`, `*out` the list, and `fc_last_error_message` the error.
///
/// # Safety
/// As for `fc_render_latex`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_latex_recover(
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
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(status) => return status,
    };
    match formula_core::render_latex_recover(src, &formula_core::bundled_font(), &options) {
        Ok(rendered) => {
            *out = Box::into_raw(Box::new(FcDisplayList::new(rendered.list, src)));
            match rendered.error {
                Some(e) => {
                    set_error(e.to_string());
                    FcStatus::Recovered
                }
                None => FcStatus::Ok,
            }
        }
        Err(e) => {
            set_error(e.to_string());
            status(&e)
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
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(status) => return status,
    };
    match formula_core::render_latex_segments(src, &formula_core::bundled_font(), &options) {
        Ok(segments) => {
            let segments = segments
                .into_iter()
                .map(|s| {
                    (
                        FcDisplayList::new(s.list, src),
                        s.penalty,
                        s.glue_after,
                        s.pre_break.map(|p| FcDisplayList::new(p, src)),
                    )
                })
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
        .map_or(10000, |(_, penalty, ..)| *penalty)
}

/// The space (em) between segment `index` and the next: keep it when the
/// next segment follows on the same line, drop it at a line break there.
/// For the last segment, the space after an explicit break that ends the
/// formula, else 0; 0 if out of range.
///
/// # Safety
/// `segments` must be a live segment list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_glue_after(segments: *const FcSegments, index: usize) -> f32 {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .map_or(0.0, |(_, _, glue, _)| *glue)
}

/// What to draw at the end of the line, on its baseline, if it breaks after
/// segment `index` (`\*` shows a `×`), owned by `segments` (do not free it);
/// NULL if there is nothing or `index` is out of range.
///
/// # Safety
/// `segments` must be a live segment list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_pre_break(
    segments: *const FcSegments,
    index: usize,
) -> *const FcDisplayList {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .and_then(|(.., pre)| pre.as_ref())
        .map_or(ptr::null(), |list| list as *const FcDisplayList)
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
    let Some(FcDisplayList { list: dl, .. }) = (unsafe { dl.as_ref() }) else {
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
    unsafe { dl.as_ref() }.map_or(0, |d| d.list.items.len())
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
    let (Some(FcDisplayList { list: dl, .. }), Some(out)) =
        (unsafe { dl.as_ref() }, unsafe { out.as_mut() })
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
        Item::Path(p) => {
            let (x0, y0, x1, y1) = p.bounds().unwrap_or_default();
            FcItem {
                kind: FcItemKind::Path,
                font: 0,
                glyph_id: 0,
                codepoint: 0,
                x: x0,
                y: y0,
                scale: 0.0,
                width: x1 - x0,
                height: y1 - y0,
            }
        }
    };
    true
}

/// The number of commands of item `index` if it is a path, else 0.
///
/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_item_path_count(
    dl: *const FcDisplayList,
    index: usize,
) -> usize {
    // SAFETY: caller contract.
    let Some(FcDisplayList { list: dl, .. }) = (unsafe { dl.as_ref() }) else {
        return 0;
    };
    match dl.items.get(index) {
        Some(Item::Path(p)) => p.commands.len(),
        _ => 0,
    }
}

/// Command `command` of path item `index`; `false` if there is none.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_item_path_command(
    dl: *const FcDisplayList,
    index: usize,
    command: usize,
    out: *mut FcPathCommand,
) -> bool {
    // SAFETY: caller contract.
    let (Some(FcDisplayList { list: dl, .. }), Some(out)) =
        (unsafe { dl.as_ref() }, unsafe { out.as_mut() })
    else {
        return false;
    };
    let Some(Item::Path(p)) = dl.items.get(index) else {
        return false;
    };
    let Some(c) = p.commands.get(command) else {
        return false;
    };
    let blank = FcPathCommand {
        verb: FcPathVerb::Close,
        x1: 0.0,
        y1: 0.0,
        x2: 0.0,
        y2: 0.0,
        x: 0.0,
        y: 0.0,
    };
    *out = match *c {
        PathCmd::MoveTo(x, y) => FcPathCommand {
            verb: FcPathVerb::MoveTo,
            x,
            y,
            ..blank
        },
        PathCmd::LineTo(x, y) => FcPathCommand {
            verb: FcPathVerb::LineTo,
            x,
            y,
            ..blank
        },
        PathCmd::QuadTo(x1, y1, x, y) => FcPathCommand {
            verb: FcPathVerb::QuadTo,
            x1,
            y1,
            x,
            y,
            ..blank
        },
        PathCmd::CubicTo(x1, y1, x2, y2, x, y) => FcPathCommand {
            verb: FcPathVerb::CubicTo,
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        },
        PathCmd::Close => blank,
    };
    true
}

/// The color of item `index`; `false` (leaving `*out` alone) if it has
/// none, to be drawn in the host's text color, or if `index` is out of range.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_item_color(
    dl: *const FcDisplayList,
    index: usize,
    out: *mut FcColor,
) -> bool {
    // SAFETY: caller contract.
    let (Some(FcDisplayList { list: dl, .. }), Some(out)) =
        (unsafe { dl.as_ref() }, unsafe { out.as_mut() })
    else {
        return false;
    };
    let color = match dl.items.get(index) {
        Some(Item::Glyph(g)) => g.color,
        Some(Item::Rule(r)) => r.color,
        Some(Item::Path(p)) => p.color,
        None => None,
    };
    let Some(c) = color else { return false };
    *out = FcColor {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    };
    true
}

/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_tag_count(dl: *const FcDisplayList) -> usize {
    // SAFETY: caller contract.
    unsafe { dl.as_ref() }.map_or(0, |d| d.list.tags.len())
}

/// Copies tag `index` into `out`; its strings live as long as `dl`. Returns
/// false if `index` is out of range.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_tag(
    dl: *const FcDisplayList,
    index: usize,
    out: *mut FcTag,
) -> bool {
    // SAFETY: caller contract.
    let (Some(dl), Some(out)) = (unsafe { dl.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let (Some(t), Some((text, reference, label))) = (dl.list.tags.get(index), dl.tags.get(index))
    else {
        return false;
    };
    *out = FcTag {
        text: text.as_ptr(),
        reference: reference.as_ptr(),
        label: label.as_ref().map_or(ptr::null(), |l| l.as_ptr()),
        has_number: t.number.is_some(),
        number: t.number.unwrap_or(0),
        x: t.x,
        y: t.y,
        width: t.width,
    };
    true
}

/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_link_count(dl: *const FcDisplayList) -> usize {
    // SAFETY: caller contract.
    unsafe { dl.as_ref() }.map_or(0, |d| d.list.links.len())
}

/// Copies link `index` into `out`; its label lives as long as `dl`. Returns
/// false if `index` is out of range.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_link(
    dl: *const FcDisplayList,
    index: usize,
    out: *mut FcLink,
) -> bool {
    // SAFETY: caller contract.
    let (Some(dl), Some(out)) = (unsafe { dl.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let (Some(l), Some(label)) = (dl.list.links.get(index), dl.links.get(index)) else {
        return false;
    };
    *out = FcLink {
        label: label.as_ptr(),
        defined: l.defined,
        x: l.x,
        y: l.y,
        width: l.width,
        height: l.height,
    };
    true
}

/// What `fc_display_list_ops` lists, in painting order.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcOp {
    /// The next glyph run (`fc_display_list_run`).
    Run = 0,
    /// The next rule (`fc_display_list_rule`).
    Rule = 1,
    /// The next filled path (`fc_display_list_fill`).
    Fill = 2,
}

/// Consecutive glyphs of one font, scale and color: what one native
/// glyph-run call draws (`CTFontDrawGlyphs`, `DWRITE_GLYPH_RUN`,
/// `Canvas.drawGlyphs`). The arrays are owned by the display list:
/// `glyph_ids[i]` is drawn at `(positions[2i], positions[2i + 1])`, its
/// baseline origin, at `scale` times the font size. Without a color
/// (`has_color` false) the glyphs take the host's text color.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcGlyphRun {
    pub font: u16,
    pub scale: f32,
    pub has_color: bool,
    pub color: FcColor,
    pub count: usize,
    pub glyph_ids: *const u16,
    pub positions: *const f32,
    pub codepoints: *const u32,
}

/// A filled rectangle, `(x, y)` its top-left corner.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FcRule {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub has_color: bool,
    pub color: FcColor,
}

/// A filled outline (nonzero winding): `verbs` are `FcPathVerb` values,
/// each taking its points from `coords` in order (move and line one x, y
/// pair, quad two, cubic three, close none). Owned by what it came from.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcFill {
    pub verb_count: usize,
    pub verbs: *const u8,
    pub coord_count: usize,
    pub coords: *const f32,
    pub has_color: bool,
    pub color: FcColor,
}

fn fc_color(packed: &PackedList, index: u32) -> (bool, FcColor) {
    match packed.color(index) {
        Some(c) => (
            true,
            FcColor {
                r: c.r,
                g: c.g,
                b: c.b,
                a: c.a,
            },
        ),
        None => (false, FcColor::default()),
    }
}

fn fill(paths: &Paths, index: usize) -> Option<FcFill> {
    if index >= paths.len() {
        return None;
    }
    let verbs =
        &paths.verbs[paths.verb_start[index] as usize..paths.verb_start[index + 1] as usize];
    let coords =
        &paths.coords[paths.coord_start[index] as usize..paths.coord_start[index + 1] as usize];
    Some(FcFill {
        verb_count: verbs.len(),
        verbs: verbs.as_ptr(),
        coord_count: coords.len(),
        coords: coords.as_ptr(),
        has_color: false,
        color: FcColor::default(),
    })
}

/// The kinds of what to paint (`FcOp` values), in order; `*count` gets
/// their number. The k-th `FC_OP_RUN` is run k, and so on. Owned by the
/// list.
///
/// # Safety
/// `dl` must be a live display list and `count` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_ops(
    dl: *const FcDisplayList,
    count: *mut usize,
) -> *const u8 {
    // SAFETY: caller contract.
    let (Some(dl), Some(count)) = (unsafe { dl.as_ref() }, unsafe { count.as_mut() }) else {
        return ptr::null();
    };
    *count = dl.packed.ops.len();
    dl.packed.ops.as_ptr()
}

/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_run_count(dl: *const FcDisplayList) -> usize {
    // SAFETY: caller contract.
    unsafe { dl.as_ref() }.map_or(0, |d| d.packed.run_count())
}

/// Glyph run `index`; false if out of range.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_run(
    dl: *const FcDisplayList,
    index: usize,
    out: *mut FcGlyphRun,
) -> bool {
    // SAFETY: caller contract.
    let (Some(dl), Some(out)) = (unsafe { dl.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let p = &dl.packed;
    if index >= p.run_count() {
        return false;
    }
    let (start, end) = (p.run_start[index] as usize, p.run_start[index + 1] as usize);
    let (has_color, color) = fc_color(p, p.run_color[index]);
    *out = FcGlyphRun {
        font: p.run_font[index],
        scale: p.run_scale[index],
        has_color,
        color,
        count: end - start,
        glyph_ids: p.glyph_ids[start..end].as_ptr(),
        positions: p.glyph_positions[2 * start..2 * end].as_ptr(),
        codepoints: p.codepoints[start..end].as_ptr(),
    };
    true
}

/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_rule_count(dl: *const FcDisplayList) -> usize {
    // SAFETY: caller contract.
    unsafe { dl.as_ref() }.map_or(0, |d| d.packed.rule_count())
}

/// Rule `index`; false if out of range.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_rule(
    dl: *const FcDisplayList,
    index: usize,
    out: *mut FcRule,
) -> bool {
    // SAFETY: caller contract.
    let (Some(dl), Some(out)) = (unsafe { dl.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let p = &dl.packed;
    if index >= p.rule_count() {
        return false;
    }
    let r = &p.rules[4 * index..4 * index + 4];
    let (has_color, color) = fc_color(p, p.rule_color[index]);
    *out = FcRule {
        x: r[0],
        y: r[1],
        width: r[2],
        height: r[3],
        has_color,
        color,
    };
    true
}

/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_fill_count(dl: *const FcDisplayList) -> usize {
    // SAFETY: caller contract.
    unsafe { dl.as_ref() }.map_or(0, |d| d.packed.paths.len())
}

/// Filled path `index`; false if out of range.
///
/// # Safety
/// `dl` must be a live display list and `out` a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_fill(
    dl: *const FcDisplayList,
    index: usize,
    out: *mut FcFill,
) -> bool {
    // SAFETY: caller contract.
    let (Some(dl), Some(out)) = (unsafe { dl.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let p = &dl.packed;
    let Some(mut f) = fill(&p.paths, index) else {
        return false;
    };
    (f.has_color, f.color) = fc_color(p, p.path_color[index]);
    *out = f;
    true
}

/// The formula's description for accessibility and copying (its source,
/// white space collapsed). Owned by the list.
///
/// # Safety
/// `dl` must be a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_display_list_alt_text(dl: *const FcDisplayList) -> *const c_char {
    // SAFETY: caller contract.
    unsafe { dl.as_ref() }.map_or(ptr::null(), |d| d.alt.as_ptr())
}

/// The outlines of the distinct glyphs of a display list, sorted by glyph
/// id, for renderers that cannot draw a glyph by id. Release with
/// `fc_glyph_outlines_free`.
#[derive(Debug)]
pub struct FcGlyphOutlines(GlyphOutlines);

/// The outlines of the glyphs of `dl`, or NULL for a NULL list.
///
/// # Safety
/// `dl` must be NULL or a live display list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_glyph_outlines(dl: *const FcDisplayList) -> *mut FcGlyphOutlines {
    // SAFETY: caller contract.
    let Some(dl) = (unsafe { dl.as_ref() }) else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(FcGlyphOutlines(GlyphOutlines::new(
        &dl.packed,
        &formula_core::bundled_font(),
    ))))
}

/// # Safety
/// `outlines` must be a live result of `fc_glyph_outlines`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_glyph_outlines_count(outlines: *const FcGlyphOutlines) -> usize {
    // SAFETY: caller contract.
    unsafe { outlines.as_ref() }.map_or(0, |o| o.0.ids.len())
}

/// Outline `index`: its glyph id in `*glyph_id` and its path in `*out`, in
/// em, y down, from the glyph's baseline origin (`has_color` false). False
/// if out of range.
///
/// # Safety
/// `outlines` must be live, `glyph_id` and `out` valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_glyph_outlines_get(
    outlines: *const FcGlyphOutlines,
    index: usize,
    glyph_id: *mut u16,
    out: *mut FcFill,
) -> bool {
    // SAFETY: caller contract.
    let (Some(o), Some(glyph_id), Some(out)) = (
        unsafe { outlines.as_ref() },
        unsafe { glyph_id.as_mut() },
        unsafe { out.as_mut() },
    ) else {
        return false;
    };
    let Some(f) = fill(&o.0.paths, index) else {
        return false;
    };
    *glyph_id = o.0.ids[index];
    *out = f;
    true
}

/// The index of glyph `glyph_id`'s outline, or `SIZE_MAX` if the list has
/// no such glyph.
///
/// # Safety
/// `outlines` must be a live result of `fc_glyph_outlines`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_glyph_outlines_find(
    outlines: *const FcGlyphOutlines,
    glyph_id: u16,
) -> usize {
    // SAFETY: caller contract.
    unsafe { outlines.as_ref() }
        .and_then(|o| o.0.find(glyph_id))
        .unwrap_or(usize::MAX)
}

/// # Safety
/// `outlines` must be NULL or a result of `fc_glyph_outlines` not yet freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_glyph_outlines_free(outlines: *mut FcGlyphOutlines) {
    if !outlines.is_null() {
        // SAFETY: allocated by Box::into_raw in fc_glyph_outlines.
        drop(unsafe { Box::from_raw(outlines) });
    }
}

/// The bundled font's vertical metrics in em, positive distances from
/// the baseline.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FcFontMetrics {
    pub ascender: f32,
    pub descender: f32,
    pub line_gap: f32,
    pub x_height: f32,
    pub cap_height: f32,
    pub axis_height: f32,
}

#[unsafe(no_mangle)]
pub extern "C" fn fc_bundled_font_metrics() -> FcFontMetrics {
    let m = formula_core::bundled_font().font_metrics();
    FcFontMetrics {
        ascender: m.ascender,
        descender: m.descender,
        line_gap: m.line_gap,
        x_height: m.x_height,
        cap_height: m.cap_height,
        axis_height: m.axis_height,
    }
}

/// A formula of a document: its status, its list (if laid out, or
/// recovered), and its error message (if failed, or recovered).
#[derive(Debug)]
struct FcFormula {
    status: FcStatus,
    list: Option<FcDisplayList>,
    error: Option<CString>,
}

/// The formulas of a document, each laid out, recovered or failed.
#[derive(Debug)]
pub struct FcDocument(Vec<FcFormula>);

/// Renders `count` formulas in order, as a document: numbers continue from
/// one to the next and `\ref` sees every `\label`. `styles` gives each
/// formula's style, or is NULL for `options.style` throughout. Release the
/// result with `fc_document_free`; each formula's status is
/// `fc_document_status` (`Recovered`, with its list and its error, for a
/// formula with an error the `noerrors` package shows the source of).
///
/// # Safety
/// `latex` must point to `count` valid NUL-terminated strings, `styles` be
/// NULL or point to `count` styles, `options` be NULL or valid, and `out` a
/// valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_document(
    latex: *const *const c_char,
    styles: *const FcStyle,
    count: usize,
    options: *const FcRenderOptions,
    out: *mut *mut FcDocument,
) -> FcStatus {
    clear_error();
    // SAFETY: caller contract.
    let Some(out) = (unsafe { out.as_mut() }) else {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    };
    *out = ptr::null_mut();
    if latex.is_null() && count > 0 {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    }
    let pointers = if count == 0 {
        &[][..]
    } else {
        // SAFETY: caller contract.
        unsafe { std::slice::from_raw_parts(latex, count) }
    };
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(status) => return status,
    };
    let mut sources = Vec::with_capacity(count);
    for (i, &p) in pointers.iter().enumerate() {
        let style = if styles.is_null() {
            options.style
        } else {
            // SAFETY: caller contract: `count` styles.
            match unsafe { *styles.add(i) } {
                FcStyle::Text => Style::Text,
                FcStyle::Display => Style::Display,
            }
        };
        // SAFETY: caller contract.
        match unsafe { source(p) } {
            Ok(src) => sources.push((src, style)),
            Err(status) => return status,
        }
    }
    let results =
        formula_core::render_document_recover(&sources, &formula_core::bundled_font(), &options)
            .into_iter()
            .zip(&sources)
            .map(|(r, &(latex, _))| match r {
                Ok(rendered) => FcFormula {
                    status: if rendered.error.is_some() {
                        FcStatus::Recovered
                    } else {
                        FcStatus::Ok
                    },
                    error: rendered.error.map(|e| c_string(&e.to_string())),
                    list: Some(FcDisplayList::new(rendered.list, latex)),
                },
                Err(e) => FcFormula {
                    status: status(&e),
                    list: None,
                    error: Some(c_string(&e.to_string())),
                },
            })
            .collect();
    *out = Box::into_raw(Box::new(FcDocument(results)));
    FcStatus::Ok
}

/// # Safety
/// `doc` must be a live document.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_count(doc: *const FcDocument) -> usize {
    // SAFETY: caller contract.
    unsafe { doc.as_ref() }.map_or(0, |d| d.0.len())
}

/// Formula `index`: OK, `Recovered` (noerrors showed its source; the error
/// is `fc_document_error`), or why it failed (`fc_document_error`).
/// `InvalidArgument` if out of range.
///
/// # Safety
/// `doc` must be a live document.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_status(doc: *const FcDocument, index: usize) -> FcStatus {
    // SAFETY: caller contract.
    match unsafe { doc.as_ref() }.and_then(|d| d.0.get(index)) {
        Some(formula) => formula.status,
        None => FcStatus::InvalidArgument,
    }
}

/// The display list of formula `index`, owned by `doc` (do not free it), or
/// NULL if it failed or is out of range.
///
/// # Safety
/// `doc` must be a live document.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_list(
    doc: *const FcDocument,
    index: usize,
) -> *const FcDisplayList {
    // SAFETY: caller contract.
    match unsafe { doc.as_ref() }
        .and_then(|d| d.0.get(index))
        .and_then(|f| f.list.as_ref())
    {
        Some(list) => list as *const FcDisplayList,
        None => ptr::null(),
    }
}

/// The error message of formula `index`, owned by `doc`, or NULL if it was
/// laid out without one.
///
/// # Safety
/// `doc` must be a live document.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_error(doc: *const FcDocument, index: usize) -> *const c_char {
    // SAFETY: caller contract.
    match unsafe { doc.as_ref() }
        .and_then(|d| d.0.get(index))
        .and_then(|f| f.error.as_ref())
    {
        Some(message) => message.as_ptr(),
        None => ptr::null(),
    }
}

/// # Safety
/// `doc` must be NULL or a pointer from `fc_render_document` that has not
/// been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_free(doc: *mut FcDocument) {
    if !doc.is_null() {
        // SAFETY: allocated by Box::into_raw in fc_render_document.
        drop(unsafe { Box::from_raw(doc) });
    }
}

// ============================================================================
// Composition IR v2 & Incremental Editing Session C ABI (Zero g/j/y Identifiers)
// ============================================================================

/// Math mode for Composition IR v2 incremental sessions (`Disp` = `$$...$$`, `Inline` = `$...$`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcMathMode {
    Disp = 0,
    Inline = 1,
}

/// Baseline-relative box dimensions in 16.16 fixed-point `EmUnit` (`ONE_EM == 65536`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcBounds {
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
}

/// Contiguous `#[repr(C)]` flat drawing command emitted by `fc_session_tape`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcFlatCmd {
    pub op: u8,
    pub slot: u8,
    pub dir_mask: u8,
    pub dashed: u8,
    /// `0` = `Inherit`, `1` = `Semantic(theme_slot)`, `2` = `FixedSrgb(fixed_color)`.
    pub paint_kind: u8,
    pub theme_slot: u8,
    pub pad0: u16,
    /// Packed `0xRRGGBBAA` when `paint_kind == 2`.
    pub fixed_color: u32,
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
    pub thickness: i32,
    pub scale: i32,
    pub codepoint: u32,
    pub src_start: u32,
    pub src_end: u32,
}

/// Per-step incremental instrumentation counters.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcStepStats {
    pub cst_rebuilt: u32,
    pub cst_reused: u32,
    pub ir_rebuilt: u32,
    pub ir_reused: u32,
    pub frame_hits: u32,
    pub frame_misses: u32,
    pub cells_computed: u32,
    pub cells_reused: u32,
}

/// Spatial hit-test result in UTF-8 byte coordinates and 16.16 `EmUnit` distance.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcHitOutcome {
    pub utf8_offset: usize,
    pub side: u8,
    pub role: u8,
    pub pad0: u16,
    pub src_start: u32,
    pub src_len: u32,
    pub distance: i32,
}

/// Scaled caret geometry in 16.16 `EmUnit`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcCaretBox {
    pub u: i32,
    pub v_base: i32,
    pub ascent: i32,
    pub descent: i32,
    pub scale: i32,
    pub role: u8,
}

/// Tight selection highlight box in 16.16 `EmUnit` (`[u, u + width] x [v, v + extent_v]`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcRectBox {
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub extent_v: i32,
}

/// Opaque stateful incremental editing session with reusable flat command & selection buffers.
#[derive(Debug)]
pub struct FcSession {
    inner: formula_core::Session,
    core_tape: formula_core::RenderTape,
    ffi_tape: Vec<FcFlatCmd>,
    sel_buf: Vec<FcRectBox>,
}

impl FcSession {
    fn sync_tape(&mut self) {
        self.inner.snapshot().emit_tape_into(&mut self.core_tape);
        self.ffi_tape.clear();
        self.ffi_tape.reserve(self.core_tape.count());
        for cmd in self.core_tape.as_slice() {
            let (paint_kind, theme_slot, fixed_color) = match cmd.ink {
                formula_core::PaintToken::Inherit => (0u8, 0u8, 0u32),
                formula_core::PaintToken::Semantic(slot) => (1u8, slot as u8, 0u32),
                formula_core::PaintToken::FixedSrgb(r, ch_2, b, a) => {
                    (2u8, 0u8, u32::from_be_bytes([r, ch_2, b, a]))
                }
            };
            self.ffi_tape.push(FcFlatCmd {
                op: cmd.op as u8,
                slot: cmd.slot as u8,
                dir_mask: cmd.dir_mask,
                dashed: cmd.dashed,
                paint_kind,
                theme_slot,
                pad0: 0,
                fixed_color,
                u: cmd.u,
                v: cmd.v,
                width: cmd.width,
                ascent: cmd.ascent,
                descent: cmd.descent,
                thickness: cmd.thickness,
                scale: cmd.scale,
                codepoint: cmd.codepoint,
                src_start: cmd.src_start,
                src_end: cmd.src_end,
            });
        }
    }
}

fn conv_fc_mode(mode: FcMathMode) -> formula_core::MathMode {
    match mode {
        FcMathMode::Disp => formula_core::MathMode::Disp,
        FcMathMode::Inline => formula_core::MathMode::Inline,
    }
}

/// Creates a blank incremental `FcSession`. Release with `fc_session_free`.
#[unsafe(no_mangle)]
pub extern "C" fn fc_session_create(mode: FcMathMode) -> *mut FcSession {
    let opts = formula_core::SessionOpts {
        mode: conv_fc_mode(mode),
        ..Default::default()
    };
    let mut sess = Box::new(FcSession {
        inner: formula_core::Session::new(opts),
        core_tape: formula_core::RenderTape::reserved(32),
        ffi_tape: Vec::with_capacity(32),
        sel_buf: Vec::new(),
    });
    sess.sync_tape();
    Box::into_raw(sess)
}

/// Creates an `FcSession` initialized with NUL-terminated UTF-8 `utf8_src`.
///
/// # Safety
/// `utf8_src` must be NULL (treated as empty) or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_with_source(
    utf8_src: *const c_char,
    mode: FcMathMode,
) -> *mut FcSession {
    let text = if utf8_src.is_null() {
        ""
    } else {
        // SAFETY: caller guarantees valid NUL-terminated string.
        match unsafe { CStr::from_ptr(utf8_src) }.to_str() {
            Ok(s) => s,
            Err(_) => {
                set_error("source is not valid UTF-8".into());
                return ptr::null_mut();
            }
        }
    };
    let opts = formula_core::SessionOpts {
        mode: conv_fc_mode(mode),
        ..Default::default()
    };
    let mut sess = Box::new(FcSession {
        inner: formula_core::Session::with_text(text, opts),
        core_tape: formula_core::RenderTape::reserved(32),
        ffi_tape: Vec::with_capacity(32),
        sel_buf: Vec::new(),
    });
    sess.sync_tape();
    Box::into_raw(sess)
}

/// Releases an `FcSession` allocated by `fc_session_create` or `fc_session_with_source`.
///
/// # Safety
/// `session` must be NULL or a live pointer returned by `fc_session_create` / `fc_session_with_source`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_free(session: *mut FcSession) {
    if !session.is_null() {
        // SAFETY: allocated by Box::into_raw above.
        drop(unsafe { Box::from_raw(session) });
    }
}

/// Replaces the entire source buffer in `session`.
///
/// # Safety
/// `session` must be a valid live `FcSession` pointer, and `utf8_src` must be a valid NUL-terminated C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_set_source(
    session: *mut FcSession,
    utf8_src: *const c_char,
) -> FcStatus {
    // SAFETY: caller guarantees valid `session`.
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return FcStatus::InvalidArgument;
    };
    if utf8_src.is_null() {
        return FcStatus::InvalidArgument;
    }
    // SAFETY: caller guarantees valid NUL-terminated `utf8_src`.
    let Ok(s) = (unsafe { CStr::from_ptr(utf8_src) }).to_str() else {
        set_error("source is not valid UTF-8".into());
        return FcStatus::InvalidArgument;
    };
    sess.inner.set_source(s);
    sess.sync_tape();
    FcStatus::Ok
}

/// Applies an incremental edit (`del_start..del_end` replaced by `insert_utf8`).
///
/// # Safety
/// `session` must be a valid live `FcSession` pointer, and `insert_utf8` must be NULL or a valid NUL-terminated C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_edit(
    session: *mut FcSession,
    del_start: usize,
    del_end: usize,
    insert_utf8: *const c_char,
) -> FcStatus {
    // SAFETY: caller guarantees valid `session`.
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return FcStatus::InvalidArgument;
    };
    let ins = if insert_utf8.is_null() {
        ""
    } else {
        // SAFETY: caller guarantees valid NUL-terminated `insert_utf8`.
        match unsafe { CStr::from_ptr(insert_utf8) }.to_str() {
            Ok(s) => s,
            Err(_) => {
                set_error("insert_utf8 is not valid UTF-8".into());
                return FcStatus::InvalidArgument;
            }
        }
    };
    if let Err(msg) = sess.inner.checked_edit(formula_core::Edit {
        delete: del_start..del_end,
        insert: ins,
    }) {
        set_error(msg.into());
        return FcStatus::InvalidArgument;
    }
    sess.sync_tape();
    FcStatus::Ok
}

/// Returns the root `FcBounds` in 16.16 `EmUnit`.
///
/// # Safety
/// `session` must be NULL or a valid `FcSession` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_bounds(session: *const FcSession) -> FcBounds {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FcBounds::default();
    };
    let b = sess.inner.snapshot().bounds();
    FcBounds {
        width: b.width,
        ascent: b.ascent,
        descent: b.descent,
    }
}

/// Returns the `FcStepStats` from the most recent compile or `fc_session_edit` step.
///
/// # Safety
/// `session` must be NULL or a valid `FcSession` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_stats(session: *const FcSession) -> FcStepStats {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FcStepStats::default();
    };
    let st = sess.inner.last_stats();
    FcStepStats {
        cst_rebuilt: st.cst_rebuilt,
        cst_reused: st.cst_reused,
        ir_rebuilt: st.ir_rebuilt,
        ir_reused: st.ir_reused,
        frame_hits: st.frame_hits,
        frame_misses: st.frame_misses,
        cells_computed: st.cells_computed,
        cells_reused: st.cells_reused,
    }
}

/// Returns a pointer to the contiguous flat `FcFlatCmd` slice owned by `session`
/// (valid until the next mutation or `fc_session_free`).
///
/// # Safety
/// `session` must be NULL or a valid `FcSession` pointer; `out_count` must be NULL or a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_tape(
    session: *const FcSession,
    out_count: *mut usize,
) -> *const FcFlatCmd {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        // SAFETY: caller contract.
        if let Some(c) = unsafe { out_count.as_mut() } {
            *c = 0;
        }
        return ptr::null();
    };
    // SAFETY: caller contract.
    if let Some(c) = unsafe { out_count.as_mut() } {
        *c = sess.ffi_tape.len();
    }
    sess.ffi_tape.as_ptr()
}

/// Performs a spatial hit-test at `(u, v)` (`u` right, `v` up from baseline in `EmUnit`).
///
/// # Safety
/// `session` must be NULL or a valid `FcSession` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_hit_test(
    session: *const FcSession,
    u: i32,
    v: i32,
) -> FcHitOutcome {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FcHitOutcome::default();
    };
    let h = sess.inner.snapshot().hit_test(u, v);
    FcHitOutcome {
        utf8_offset: h.utf8_offset,
        side: h.side as u8,
        role: h.role as u8,
        pad0: 0,
        src_start: h.src_start,
        src_len: h.src_len,
        distance: h.distance,
    }
}

/// Returns the scaled `FcCaretBox` at `utf8_offset` (`side`: `0` = `Upstream`, `1` = `Downstream`).
///
/// # Safety
/// `session` must be NULL or a valid `FcSession` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_caret_rect(
    session: *const FcSession,
    utf8_offset: usize,
    side: u8,
) -> FcCaretBox {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FcCaretBox::default();
    };
    let c_side =
        formula_core::CaretSide::from_u8(side).unwrap_or(formula_core::CaretSide::Downstream);
    let c = sess.inner.snapshot().caret_rect(utf8_offset, c_side);
    FcCaretBox {
        u: c.u,
        v_base: c.v_base,
        ascent: c.ascent,
        descent: c.descent,
        scale: c.scale,
        role: c.role as u8,
    }
}

/// Computes highlight boxes for `[start_utf8, end_utf8)` into `session`'s reusable buffer.
///
/// # Safety
/// `session` must be NULL or a valid live `FcSession` pointer; `out_count` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_selection_rects(
    session: *mut FcSession,
    start_utf8: usize,
    end_utf8: usize,
    out_count: *mut usize,
) -> *const FcRectBox {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_mut() }) else {
        // SAFETY: caller contract.
        if let Some(c) = unsafe { out_count.as_mut() } {
            *c = 0;
        }
        return ptr::null();
    };
    let rects = sess.inner.snapshot().selection_rects(start_utf8..end_utf8);
    sess.sel_buf.clear();
    sess.sel_buf.extend(rects.into_iter().map(|r| FcRectBox {
        u: r.u,
        v: r.v,
        width: r.width,
        extent_v: r.extent_v,
    }));
    // SAFETY: caller contract.
    if let Some(c) = unsafe { out_count.as_mut() } {
        *c = sess.sel_buf.len();
    }
    sess.sel_buf.as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_session_c_abi_round_trip() {
        // SAFETY: all pointers are valid C literals or live handles freed once at the end.
        unsafe {
            let sess = fc_session_with_source(c"\\frac{a + b}{c + d}".as_ptr(), FcMathMode::Disp);
            assert!(!sess.is_null());
            let b0 = fc_session_bounds(sess);
            assert!(b0.width > 0 && b0.ascent > 0 && b0.descent > 0);

            let mut count = 0usize;
            let tape_ptr = fc_session_tape(sess, &mut count);
            assert!(count >= 5 && !tape_ptr.is_null());

            assert_eq!(fc_session_edit(sess, 6, 7, c"x_1".as_ptr()), FcStatus::Ok);
            let st = fc_session_stats(sess);
            assert!(st.cst_reused >= 1);
            assert!(st.frame_hits >= 2);

            let caret = fc_session_caret_rect(sess, 6, 1);
            assert!(caret.scale > 0);
            let hit = fc_session_hit_test(sess, caret.u + 1000, caret.v_base + 5000);
            assert!(hit.utf8_offset <= 22);

            let mut sel_count = 0usize;
            let sel_ptr = fc_session_selection_rects(sess, 6, 9, &mut sel_count);
            assert!(sel_count >= 1 && !sel_ptr.is_null());

            fc_session_free(sess);
        }
    }

    #[test]
    fn round_trip() {
        // SAFETY: every pointer passed is a C string literal, NULL, or a handle
        // this test got from the API and releases exactly once.
        unsafe {
            let mut dl = ptr::null_mut();
            let display = FcRenderOptions {
                style: FcStyle::Display,
                ..OPTIONS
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
    fn item_colors() {
        // SAFETY: every pointer passed is a C string literal, NULL, or a handle
        // this test got from the API and releases exactly once.
        unsafe {
            let mut dl = ptr::null_mut();
            let st = fc_render_latex(c"a \\textcolor{blue}{b}".as_ptr(), ptr::null(), &mut dl);
            assert_eq!(st, FcStatus::Ok);
            let mut color = FcColor::default();
            assert!(!fc_display_list_item_color(dl, 0, &mut color));
            assert_eq!(color, FcColor::default());
            assert!(fc_display_list_item_color(dl, 1, &mut color));
            assert_eq!(
                color,
                FcColor {
                    r: 0,
                    g: 0,
                    b: 255,
                    a: 255
                }
            );
            assert!(!fc_display_list_item_color(dl, 2, &mut color));
            fc_display_list_free(dl);
        }
    }

    #[test]
    fn path_items() {
        // SAFETY: every pointer passed is a C string literal, NULL, or a handle
        // this test got from the API and releases exactly once.
        unsafe {
            let mut dl = ptr::null_mut();
            let st = fc_render_latex(c"\\cancel{x}".as_ptr(), ptr::null(), &mut dl);
            assert_eq!(st, FcStatus::Ok);
            // The glyph, then the line: a filled rectangle.
            let mut item = std::mem::zeroed::<FcItem>();
            fc_display_list_item(dl, 1, &mut item);
            assert_eq!(item.kind, FcItemKind::Path);
            assert!(item.width > 0.0 && item.height > item.width);
            assert_eq!(fc_display_list_item_path_count(dl, 0), 0);
            assert_eq!(fc_display_list_item_path_count(dl, 1), 5);
            let mut cmd = std::mem::zeroed::<FcPathCommand>();
            assert!(fc_display_list_item_path_command(dl, 1, 0, &mut cmd));
            assert_eq!(cmd.verb, FcPathVerb::MoveTo);
            // Every point lies in the item's box.
            for k in 0..4 {
                assert!(fc_display_list_item_path_command(dl, 1, k, &mut cmd));
                assert!(cmd.x >= item.x && cmd.x <= item.x + item.width);
                assert!(cmd.y >= item.y && cmd.y <= item.y + item.height);
            }
            assert!(fc_display_list_item_path_command(dl, 1, 4, &mut cmd));
            assert_eq!(cmd.verb, FcPathVerb::Close);
            assert!(!fc_display_list_item_path_command(dl, 1, 5, &mut cmd));
            assert!(!fc_display_list_item_path_command(dl, 0, 0, &mut cmd));
            fc_display_list_free(dl);
        }
    }

    #[test]
    fn runs_rules_fills_and_outlines() {
        // SAFETY: every pointer passed is a C string literal, NULL, a local,
        // or a handle this test got from the API and releases exactly once.
        unsafe {
            let mut dl = ptr::null_mut();
            let st = fc_render_latex(
                c"\\frac{ab}{\\cancel{c}} \\color{red}{d}".as_ptr(),
                ptr::null(),
                &mut dl,
            );
            assert_eq!(st, FcStatus::Ok);
            let mut n = 0;
            let ops = std::slice::from_raw_parts(fc_display_list_ops(dl, &mut n), n);
            let count = |k: FcOp| ops.iter().filter(|&&o| o == k as u8).count();
            assert_eq!(count(FcOp::Run), fc_display_list_run_count(dl));
            assert_eq!(count(FcOp::Rule), fc_display_list_rule_count(dl));
            assert_eq!(count(FcOp::Fill), fc_display_list_fill_count(dl));
            assert_eq!(fc_display_list_rule_count(dl), 1);
            assert_eq!(fc_display_list_fill_count(dl), 1);
            // The runs hold every glyph item, in order.
            let mut glyphs = Vec::new();
            for i in 0..fc_display_list_item_count(dl) {
                let mut item = std::mem::zeroed::<FcItem>();
                fc_display_list_item(dl, i, &mut item);
                if item.kind == FcItemKind::Glyph {
                    glyphs.push((item.glyph_id, item.x, item.y));
                }
            }
            let mut from_runs = Vec::new();
            let mut run = std::mem::zeroed::<FcGlyphRun>();
            let mut last_color = None;
            for r in 0..fc_display_list_run_count(dl) {
                assert!(fc_display_list_run(dl, r, &mut run));
                let ids = std::slice::from_raw_parts(run.glyph_ids, run.count);
                let xy = std::slice::from_raw_parts(run.positions, 2 * run.count);
                for (k, &id) in ids.iter().enumerate() {
                    from_runs.push((id, xy[2 * k], xy[2 * k + 1]));
                }
                last_color = run.has_color.then_some(run.color);
            }
            assert!(!fc_display_list_run(
                dl,
                fc_display_list_run_count(dl),
                &mut run
            ));
            assert_eq!(from_runs, glyphs);
            assert_eq!(
                last_color,
                Some(FcColor {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255
                })
            );
            let mut rule = FcRule::default();
            assert!(fc_display_list_rule(dl, 0, &mut rule));
            assert!(rule.width > 0.0 && !rule.has_color);
            let mut f = std::mem::zeroed::<FcFill>();
            assert!(fc_display_list_fill(dl, 0, &mut f));
            assert_eq!(f.verb_count, 5);
            assert_eq!(*f.verbs, FcPathVerb::MoveTo as u8);
            assert_eq!(f.coord_count, 8);
            // Outlines: one per distinct glyph, found by id.
            let o = fc_glyph_outlines(dl);
            let distinct: std::collections::BTreeSet<u16> = glyphs.iter().map(|g| g.0).collect();
            assert_eq!(fc_glyph_outlines_count(o), distinct.len());
            for &id in &distinct {
                let i = fc_glyph_outlines_find(o, id);
                let mut got = 0;
                assert!(fc_glyph_outlines_get(o, i, &mut got, &mut f));
                assert_eq!(got, id);
                assert!(f.verb_count > 0);
            }
            assert_eq!(fc_glyph_outlines_find(o, u16::MAX), usize::MAX);
            fc_glyph_outlines_free(o);
            let alt = CStr::from_ptr(fc_display_list_alt_text(dl));
            assert_eq!(
                alt.to_str().unwrap(),
                "\\frac{ab}{\\cancel{c}} \\color{red}{d}"
            );
            fc_display_list_free(dl);
            let m = fc_bundled_font_metrics();
            assert!((m.axis_height - 0.25).abs() < 1e-6);
        }
    }

    #[test]
    fn reports_parse_errors() {
        // SAFETY: every pointer passed is a C string literal, NULL, or a handle
        // this test got from the API and releases exactly once.
        unsafe {
            let mut dl = ptr::null_mut();
            let st = fc_render_latex(c"\\nope".as_ptr(), ptr::null(), &mut dl);
            assert_eq!(st, FcStatus::ParseError);
            assert!(dl.is_null());
            let msg = CStr::from_ptr(fc_last_error_message()).to_str().unwrap();
            assert!(msg.contains("Undefined control sequence"));
        }
    }

    #[test]
    fn segments_and_line_breaking() {
        // SAFETY: every pointer passed is a C string literal, NULL, or a handle
        // this test got from the API and releases exactly once.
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
            assert!(fc_segments_pre_break(segs, 0).is_null());
            fc_segments_free(segs);

            // `\*` breaks with a × at the end of the line.
            let mut segs = ptr::null_mut();
            let st = fc_render_latex_segments(c"a\\*b".as_ptr(), ptr::null(), &mut segs);
            assert_eq!(st, FcStatus::Ok);
            assert_eq!(fc_segments_penalty(segs, 0), 50);
            assert!(fc_draw_list_ok(fc_segments_pre_break(segs, 0)));
            assert!(fc_segments_pre_break(segs, 1).is_null());
            fc_segments_free(segs);

            // A narrow display is broken into lines, so it is taller.
            let mut one = ptr::null_mut();
            let mut two = ptr::null_mut();
            let src = c"a = b + c + d + e + f".as_ptr();
            let wide = FcRenderOptions {
                style: FcStyle::Display,
                ..OPTIONS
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

    const OPTIONS: FcRenderOptions = FcRenderOptions {
        style: FcStyle::Text,
        max_width: 0.0,
        overflow: FcOverflow::Linebreak,
        tags: FcTagMode::None,
        tag_side: FcTagSide::Right,
        equation_counter: 0,
        labels: ptr::null(),
        label_count: 0,
        packages: ptr::null(),
        package_count: 0,
        package_options: ptr::null(),
        package_option_count: 0,
    };

    #[test]
    fn packages_load_physics() {
        // SAFETY: every pointer passed is a C string literal or a handle this
        // test got from the API and releases exactly once.
        unsafe {
            let mut dl = ptr::null_mut();
            let src = c"\\abs{x}";
            assert_eq!(
                fc_render_latex(src.as_ptr(), &OPTIONS, &mut dl),
                FcStatus::ParseError
            );
            let names = [c"physics".as_ptr()];
            let arrow = FcPackageOption {
                package: c"physics".as_ptr(),
                key: c"arrowdel".as_ptr(),
                value: c"true".as_ptr(),
            };
            let physics = FcRenderOptions {
                packages: names.as_ptr(),
                package_count: 1,
                package_options: &arrow,
                package_option_count: 1,
                ..OPTIONS
            };
            assert_eq!(
                fc_render_latex(src.as_ptr(), &physics, &mut dl),
                FcStatus::Ok
            );
            fc_display_list_free(dl);
            // A package not known is an invalid argument.
            let unknown = [c"nope".as_ptr()];
            let bad = FcRenderOptions {
                packages: unknown.as_ptr(),
                package_count: 1,
                ..OPTIONS
            };
            assert_eq!(
                fc_render_latex(src.as_ptr(), &bad, &mut dl),
                FcStatus::InvalidArgument
            );
        }
    }

    #[test]
    fn noerrors_recovers_formulas_with_errors() {
        // SAFETY: every pointer passed is a C string literal, NULL, or a handle
        // this test got from the API and releases exactly once.
        unsafe {
            let names = [c"noerrors".as_ptr()];
            let options = FcRenderOptions {
                packages: names.as_ptr(),
                package_count: 1,
                ..OPTIONS
            };
            let mut dl = ptr::null_mut();
            let src = c"\\frac{a}";
            // fc_render_latex still fails; fc_render_latex_recover shows the
            // source and the error.
            assert_eq!(
                fc_render_latex(src.as_ptr(), &options, &mut dl),
                FcStatus::ParseError
            );
            assert!(dl.is_null());
            assert_eq!(
                fc_render_latex_recover(src.as_ptr(), &options, &mut dl),
                FcStatus::Recovered
            );
            assert!(!dl.is_null() && fc_display_list_item_count(dl) > 1);
            let message = CStr::from_ptr(fc_last_error_message()).to_str().unwrap();
            assert!(message.starts_with("parse error"), "{message}");
            let mut color = std::mem::zeroed::<FcColor>();
            assert!(fc_display_list_item_color(dl, 0, &mut color));
            assert_eq!((color.r, color.g, color.b), (255, 255, 0));
            fc_display_list_free(dl);
            assert_eq!(
                fc_render_latex_recover(c"x".as_ptr(), &options, &mut dl),
                FcStatus::Ok
            );
            assert!(fc_last_error_message().is_null());
            fc_display_list_free(dl);
            assert_eq!(
                fc_render_latex_recover(src.as_ptr(), &OPTIONS, &mut dl),
                FcStatus::ParseError
            );
            assert!(dl.is_null());
            // In a document: the list and the error.
            let sources = [c"x".as_ptr(), src.as_ptr()];
            let mut doc = ptr::null_mut();
            assert_eq!(
                fc_render_document(sources.as_ptr(), ptr::null(), 2, &options, &mut doc),
                FcStatus::Ok
            );
            assert_eq!(fc_document_status(doc, 0), FcStatus::Ok);
            assert_eq!(fc_document_status(doc, 1), FcStatus::Recovered);
            assert!(!fc_document_list(doc, 1).is_null());
            assert!(!fc_document_error(doc, 1).is_null());
            assert!(fc_document_error(doc, 0).is_null());
            fc_document_free(doc);
        }
    }

    #[test]
    fn equation_numbers_and_references() {
        // SAFETY: every pointer passed is a C string literal, NULL, or a handle
        // this test got from the API and releases exactly once.
        unsafe {
            let label = FcLabel {
                name: c"earlier".as_ptr(),
                reference: c"7".as_ptr(),
            };
            let options = FcRenderOptions {
                style: FcStyle::Display,
                max_width: 20.0,
                tags: FcTagMode::Ams,
                equation_counter: 2,
                labels: &label,
                label_count: 1,
                ..OPTIONS
            };
            let mut dl = ptr::null_mut();
            let src = c"\\begin{equation} x = \\eqref{earlier} \\label{here} \\end{equation}";
            assert_eq!(
                fc_render_latex(src.as_ptr(), &options, &mut dl),
                FcStatus::Ok
            );
            assert_eq!(fc_display_list_tag_count(dl), 1);
            let mut tag = std::mem::zeroed::<FcTag>();
            assert!(fc_display_list_tag(dl, 0, &mut tag));
            assert!(tag.has_number && tag.number == 3);
            assert_eq!(CStr::from_ptr(tag.text).to_str(), Ok("(3)"));
            assert_eq!(CStr::from_ptr(tag.reference).to_str(), Ok("3"));
            assert_eq!(CStr::from_ptr(tag.label).to_str(), Ok("here"));
            assert!(!fc_display_list_tag(dl, 1, &mut tag));
            let mut link = std::mem::zeroed::<FcLink>();
            assert_eq!(fc_display_list_link_count(dl), 1);
            assert!(fc_display_list_link(dl, 0, &mut link));
            assert!(link.defined && link.width > 0.0);
            assert_eq!(CStr::from_ptr(link.label).to_str(), Ok("earlier"));
            fc_display_list_free(dl);

            // A document: the reference comes first, the label later.
            let sources = [
                c"\\eqref{b}".as_ptr(),
                c"y \\tag{B} \\label{b}".as_ptr(),
                c"z \\tag{C} \\label{b}".as_ptr(),
            ];
            let mut doc = ptr::null_mut();
            assert_eq!(
                fc_render_document(sources.as_ptr(), ptr::null(), 3, &options, &mut doc),
                FcStatus::Ok
            );
            assert_eq!(fc_document_count(doc), 3);
            let first = fc_document_list(doc, 0);
            assert!(fc_display_list_link(first, 0, &mut link) && link.defined);
            assert_eq!(fc_document_status(doc, 2), FcStatus::DuplicateLabel);
            assert!(fc_document_list(doc, 2).is_null());
            let msg = CStr::from_ptr(fc_document_error(doc, 2)).to_str().unwrap();
            assert!(msg.contains("multiply defined"), "{msg}");
            assert!(fc_document_error(doc, 0).is_null());
            assert_eq!(fc_document_status(doc, 3), FcStatus::InvalidArgument);
            fc_document_free(doc);
        }
    }

    unsafe fn fc_draw_list_ok(list: *const FcDisplayList) -> bool {
        // SAFETY: caller passes a live list.
        !list.is_null() && unsafe { fc_display_list_metrics(list) }.width > 0.0
    }
}
