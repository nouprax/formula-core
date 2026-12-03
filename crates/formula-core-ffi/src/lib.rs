//! Stable C ABI over `formula-core`. The matching header is `include/formula_core.h`.
//!
//! Ownership: `fc_render_latex` returns a heap-allocated `FcFormula` that the
//! caller must release with `fc_formula_free`. Error messages are stored per
//! thread and stay valid until the next `fc_*` call on that thread.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::ptr;

use formula_core::{
    Error, MathFont, Overflow, PaintToken, RenderOptions, RenderTape, ShapeOutlines, Snapshot,
    Style, TagMode, TagSide, em_add, em_to_f32,
};

/// A C copy of `s`; NUL bytes, which C strings cannot hold, are dropped.
fn c_string(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

fn convert_flat_cmd(cmd: &formula_core::FlatCmd) -> FcFlatCmd {
    let (paint_kind, theme_slot, fixed_color) = match cmd.ink {
        PaintToken::Inherit => (0u8, 0u8, 0u32),
        PaintToken::Semantic(slot) => {
            let (r, c2, b, a) = slot.default_channels();
            (1u8, slot as u8, u32::from_be_bytes([r, c2, b, a]))
        }
        PaintToken::FixedSrgb(r, c2, b, a) => (2u8, 0u8, u32::from_be_bytes([r, c2, b, a])),
    };
    FcFlatCmd {
        op: cmd.op as u8,
        slot: cmd.slot as u8,
        dir_mask: cmd.dir_mask,
        dashed: cmd.dashed,
        paint_kind,
        theme_slot,
        shape_id: cmd.shape_id,
        fixed_color,
        u: cmd.u,
        v: cmd.v,
        width: cmd.width,
        ascent: cmd.ascent,
        descent: cmd.descent,
        thickness: cmd.thickness,
        scale: cmd.scale,
        codepoint: cmd.codepoint,
        step_start: cmd.step_start,
        step_count: cmd.step_count,
        src_start: cmd.src_start,
        src_end: cmd.src_end,
    }
}

fn convert_path_step(st: &formula_core::PathStep) -> FcPathStep {
    FcPathStep {
        verb: st.verb as u8,
        reserved0: 0,
        reserved1: 0,
        reserved2: 0,
        u1: st.u1,
        v1: st.v1,
        u2: st.u2,
        v2: st.v2,
        u: st.u,
        v: st.v,
    }
}

/// Opaque handle to a laid-out formula snapshot and its flat command tape.
#[derive(Debug)]
pub struct FcFormula {
    snapshot: Snapshot,
    tape: RenderTape,
    ffi_cmds: Vec<FcFlatCmd>,
    ffi_steps: Vec<FcPathStep>,
    tape_bytes: Vec<u8>,
    tags: Vec<(CString, CString, Option<CString>)>,
    links: Vec<CString>,
    alt: CString,
}

impl FcFormula {
    fn new(snapshot: Snapshot, latex: &str) -> Self {
        let tape = snapshot.emit_tape();
        let ffi_cmds = tape.as_slice().iter().map(convert_flat_cmd).collect();
        let ffi_steps = tape.steps().iter().map(convert_path_step).collect();
        let tape_bytes = tape.encode_tape();
        let tags = snapshot
            .marks()
            .iter()
            .map(|m| {
                (
                    c_string(&m.text),
                    c_string(&m.reference),
                    m.label.as_deref().map(c_string),
                )
            })
            .collect();
        let links = snapshot
            .links()
            .iter()
            .map(|l| c_string(&l.label))
            .collect();
        FcFormula {
            snapshot,
            tape,
            ffi_cmds,
            ffi_steps,
            tape_bytes,
            tags,
            links,
            alt: c_string(&formula_core::alt_text(latex)),
        }
    }
}

/// Opaque handle to deduplicated glyph outlines sorted by `shape_id`.
#[derive(Debug)]
pub struct FcShapeOutlines {
    ids: Vec<u16>,
    verb_start: Vec<usize>,
    coord_start: Vec<usize>,
    verbs: Vec<u8>,
    coords: Vec<f32>,
}

impl FcShapeOutlines {
    fn from_tape(tape: &RenderTape, font: &dyn MathFont) -> Self {
        let core = ShapeOutlines::from_tape(tape, font);
        let n = core.count();
        let mut ids = Vec::with_capacity(n);
        let mut verb_start = Vec::with_capacity(n + 1);
        let mut coord_start = Vec::with_capacity(n + 1);
        let mut verbs = Vec::new();
        let mut coords = Vec::new();
        for i in 0..n {
            if let Some((id, st_slice)) = core.item(i) {
                ids.push(id);
                verb_start.push(verbs.len());
                coord_start.push(coords.len());
                for st in st_slice {
                    verbs.push(st.verb as u8);
                    match st.verb {
                        formula_core::PathVerb::MoveTo | formula_core::PathVerb::LineTo => {
                            coords.extend_from_slice(&[em_to_f32(st.u), -em_to_f32(st.v)]);
                        }
                        formula_core::PathVerb::QuadTo => {
                            coords.extend_from_slice(&[
                                em_to_f32(st.u1),
                                -em_to_f32(st.v1),
                                em_to_f32(st.u),
                                -em_to_f32(st.v),
                            ]);
                        }
                        formula_core::PathVerb::CubicTo => {
                            coords.extend_from_slice(&[
                                em_to_f32(st.u1),
                                -em_to_f32(st.v1),
                                em_to_f32(st.u2),
                                -em_to_f32(st.v2),
                                em_to_f32(st.u),
                                -em_to_f32(st.v),
                            ]);
                        }
                        formula_core::PathVerb::Close => {}
                    }
                }
            }
        }
        verb_start.push(verbs.len());
        coord_start.push(coords.len());
        Self {
            ids,
            verb_start,
            coord_start,
            verbs,
            coords,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcStatus {
    Ok = 0,
    InvalidArgument = 1,
    ParseError = 2,
    DuplicateLabel = 3,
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
pub enum FcPathVerb {
    MoveTo = 0,
    LineTo = 1,
    QuadTo = 2,
    CubicTo = 3,
    Close = 4,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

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

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FcFontMetrics {
    pub ascender: f32,
    pub descender: f32,
    pub line_gap: f32,
    pub x_height: f32,
    pub cap_height: f32,
    pub axis_height: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcOverflow {
    Linebreak = 0,
    Scale = 1,
    Overflow = 2,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcTagMode {
    None = 0,
    Ams = 1,
    All = 2,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcTagSide {
    Right = 0,
    Left = 1,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcLabel {
    pub name: *const c_char,
    pub reference: *const c_char,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcPackageOption {
    pub package: *const c_char,
    pub key: *const c_char,
    pub value: *const c_char,
}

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
    pub packages: *const *const c_char,
    pub package_count: usize,
    pub package_options: *const FcPackageOption,
    pub package_option_count: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FcTag {
    pub text: *const c_char,
    pub reference: *const c_char,
    pub label: *const c_char,
    pub has_number: bool,
    pub number: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
}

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

/// In-line formula segments separated by allowed line breaks.
#[derive(Debug)]
pub struct FcSegments(Vec<(FcFormula, i32, f32, Option<FcFormula>)>);

/// Multi-formula rendered document.
#[derive(Debug)]
pub struct FcDocument(Vec<(FcStatus, Option<FcFormula>, Option<CString>)>);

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

/// The bundled math font (OpenType data). Static data: do not free.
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

/// Reads C `FcRenderOptions` into Rust `RenderOptions`.
///
/// # Safety
/// `options` must be NULL or valid, with valid pointer slices for non-zero counts.
unsafe fn to_options(options: *const FcRenderOptions) -> Result<RenderOptions, FcStatus> {
    // SAFETY: caller contract.
    let Some(o) = (unsafe { options.as_ref() }) else {
        return Ok(RenderOptions::default());
    };
    let mut labels = std::collections::BTreeMap::new();
    if !o.labels.is_null() {
        // SAFETY: caller contract.
        for label in unsafe { std::slice::from_raw_parts(o.labels, o.label_count) } {
            // SAFETY: caller contract.
            let (name, reference) =
                unsafe { (read_c_str(label.name)?, read_c_str(label.reference)?) };
            labels.insert(name.to_string(), reference.to_string());
        }
    }
    let mut packages = Vec::new();
    if !o.packages.is_null() {
        // SAFETY: caller contract.
        for &name in unsafe { std::slice::from_raw_parts(o.packages, o.package_count) } {
            // SAFETY: caller contract.
            packages.push(unsafe { read_c_str(name)? }.to_string());
        }
    }
    let mut package_options =
        std::collections::BTreeMap::<String, std::collections::BTreeMap<String, String>>::new();
    if !o.package_options.is_null() {
        // SAFETY: caller contract.
        let opts = unsafe { std::slice::from_raw_parts(o.package_options, o.package_option_count) };
        for option in opts {
            // SAFETY: caller contract.
            let (package, key, value) = unsafe {
                (
                    read_c_str(option.package)?,
                    read_c_str(option.key)?,
                    read_c_str(option.value)?,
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

fn status_of_error(e: &Error) -> FcStatus {
    match e {
        Error::DuplicateLabel(_) => FcStatus::DuplicateLabel,
        Error::Options(_) => FcStatus::InvalidArgument,
        Error::Parse { .. } => FcStatus::ParseError,
    }
}

/// Validates and borrows a UTF-8 C string.
///
/// # Safety
/// `ptr` must be NULL or a valid NUL-terminated string.
unsafe fn read_c_str<'a>(ptr: *const c_char) -> Result<&'a str, FcStatus> {
    if ptr.is_null() {
        set_error("null argument".into());
        return Err(FcStatus::InvalidArgument);
    }
    // SAFETY: checked non-null; validity is caller contract.
    unsafe { CStr::from_ptr(ptr) }.to_str().map_err(|_| {
        set_error("input is not valid UTF-8".into());
        FcStatus::InvalidArgument
    })
}

/// Parses and lays out `latex_utf8` into `*out`.
///
/// # Safety
/// `latex_utf8` must be NUL-terminated, `options` NULL or valid, and `out` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_latex(
    latex_utf8: *const c_char,
    options: *const FcRenderOptions,
    out: *mut *mut FcFormula,
) -> FcStatus {
    clear_error();
    // SAFETY: caller contract.
    let Some(out) = (unsafe { out.as_mut() }) else {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    };
    *out = ptr::null_mut();
    // SAFETY: caller contract.
    let src = match unsafe { read_c_str(latex_utf8) } {
        Ok(src) => src,
        Err(st) => return st,
    };
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(st) => return st,
    };
    match formula_core::render_latex(src, &formula_core::bundled_font(), &options) {
        Ok(snap) => {
            *out = Box::into_raw(Box::new(FcFormula::new(snap, src)));
            FcStatus::Ok
        }
        Err(e) => {
            set_error(e.to_string());
            status_of_error(&e)
        }
    }
}

/// `fc_render_latex`, recovering errors with `noerrors` when loaded.
///
/// # Safety
/// Same as `fc_render_latex`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_latex_recover(
    latex_utf8: *const c_char,
    options: *const FcRenderOptions,
    out: *mut *mut FcFormula,
) -> FcStatus {
    clear_error();
    // SAFETY: caller contract.
    let Some(out) = (unsafe { out.as_mut() }) else {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    };
    *out = ptr::null_mut();
    // SAFETY: caller contract.
    let src = match unsafe { read_c_str(latex_utf8) } {
        Ok(src) => src,
        Err(st) => return st,
    };
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(st) => return st,
    };
    match formula_core::render_latex_recover(src, &formula_core::bundled_font(), &options) {
        Ok(rendered) => {
            *out = Box::into_raw(Box::new(FcFormula::new(rendered.snapshot, src)));
            if let Some(e) = rendered.error {
                set_error(e.to_string());
                FcStatus::Recovered
            } else {
                FcStatus::Ok
            }
        }
        Err(e) => {
            set_error(e.to_string());
            status_of_error(&e)
        }
    }
}

/// Releases an `FcFormula` allocated by `fc_render_latex` or `fc_render_latex_recover`.
///
/// # Safety
/// `formula` must be NULL or a live pointer returned by `fc_render_latex*`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_free(formula: *mut FcFormula) {
    if !formula.is_null() {
        // SAFETY: caller contract.
        drop(unsafe { Box::from_raw(formula) });
    }
}

/// Floating-point metrics in em (`ink_left <= 0`, `ink_right >= width`).
///
/// # Safety
/// `formula` must be NULL or a valid `FcFormula` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_metrics(formula: *const FcFormula) -> FcMetrics {
    // SAFETY: caller contract.
    let Some(f) = (unsafe { formula.as_ref() }) else {
        return FcMetrics::default();
    };
    let b = f.snapshot.bounds();
    FcMetrics {
        width: em_to_f32(b.width),
        ascent: em_to_f32(b.ascent),
        descent: em_to_f32(b.descent),
        ink_left: em_to_f32(f.snapshot.ink_start()),
        ink_right: em_to_f32(f.snapshot.ink_end()),
    }
}

/// Fixed-point 16.16 `EmUnit` bounds (`1 em == 65536`).
///
/// # Safety
/// `formula` must be NULL or a valid `FcFormula` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_bounds(formula: *const FcFormula) -> FcBounds {
    // SAFETY: caller contract.
    let Some(f) = (unsafe { formula.as_ref() }) else {
        return FcBounds::default();
    };
    let b = f.snapshot.bounds();
    FcBounds {
        width: b.width,
        ascent: b.ascent,
        descent: b.descent,
        ink_start: f.snapshot.ink_start(),
        ink_end: f.snapshot.ink_end(),
    }
}

/// Contiguous slice of `FcFlatCmd` commands in painting order, owned by `formula`.
///
/// # Safety
/// `formula` and `out_count` must be NULL or valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_tape(
    formula: *const FcFormula,
    out_count: *mut usize,
) -> *const FcFlatCmd {
    // SAFETY: caller contract.
    let Some(f) = (unsafe { formula.as_ref() }) else {
        // SAFETY: caller contract.
        if let Some(c) = unsafe { out_count.as_mut() } {
            *c = 0;
        }
        return ptr::null();
    };
    // SAFETY: caller contract.
    if let Some(c) = unsafe { out_count.as_mut() } {
        *c = f.ffi_cmds.len();
    }
    f.ffi_cmds.as_ptr()
}

/// Contiguous slice of `FcPathStep` contour steps referenced by `FillContour` commands.
///
/// # Safety
/// `formula` and `out_count` must be NULL or valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_steps(
    formula: *const FcFormula,
    out_count: *mut usize,
) -> *const FcPathStep {
    // SAFETY: caller contract.
    let Some(f) = (unsafe { formula.as_ref() }) else {
        // SAFETY: caller contract.
        if let Some(c) = unsafe { out_count.as_mut() } {
            *c = 0;
        }
        return ptr::null();
    };
    // SAFETY: caller contract.
    if let Some(c) = unsafe { out_count.as_mut() } {
        *c = f.ffi_steps.len();
    }
    f.ffi_steps.as_ptr()
}

/// Encoded `FCTP` binary tape bytes owned by `formula`.
///
/// # Safety
/// `formula` and `out_len` must be NULL or valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_tape_bytes(
    formula: *const FcFormula,
    out_len: *mut usize,
) -> *const u8 {
    // SAFETY: caller contract.
    let Some(f) = (unsafe { formula.as_ref() }) else {
        // SAFETY: caller contract.
        if let Some(n) = unsafe { out_len.as_mut() } {
            *n = 0;
        }
        return ptr::null();
    };
    // SAFETY: caller contract.
    if let Some(n) = unsafe { out_len.as_mut() } {
        *n = f.tape_bytes.len();
    }
    f.tape_bytes.as_ptr()
}

/// Accessibility / copy description owned by `formula`.
///
/// # Safety
/// `formula` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_alt_text(formula: *const FcFormula) -> *const c_char {
    // SAFETY: caller contract.
    let Some(f) = (unsafe { formula.as_ref() }) else {
        return ptr::null();
    };
    f.alt.as_ptr()
}

/// Number of equation tags / numbers attached to `formula`.
///
/// # Safety
/// `formula` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_tag_count(formula: *const FcFormula) -> usize {
    // SAFETY: caller contract.
    unsafe { formula.as_ref() }.map_or(0, |f| f.snapshot.marks().len())
}

/// Reads equation tag `index` into `*out`.
///
/// # Safety
/// `formula` must be NULL or valid, and `out` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_tag(
    formula: *const FcFormula,
    index: usize,
    out: *mut FcTag,
) -> bool {
    // SAFETY: caller contract.
    let (Some(f), Some(out)) = (unsafe { formula.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let (Some(m), Some((text, reference, label))) =
        (f.snapshot.marks().get(index), f.tags.get(index))
    else {
        return false;
    };
    *out = FcTag {
        text: text.as_ptr(),
        reference: reference.as_ptr(),
        label: label.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
        has_number: m.number.is_some(),
        number: m.number.unwrap_or(0),
        x: em_to_f32(m.u),
        y: -em_to_f32(m.v),
        width: em_to_f32(m.width),
    };
    true
}

/// Number of `\ref` / `\eqref` link hit areas attached to `formula`.
///
/// # Safety
/// `formula` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_link_count(formula: *const FcFormula) -> usize {
    // SAFETY: caller contract.
    unsafe { formula.as_ref() }.map_or(0, |f| f.snapshot.links().len())
}

/// Reads `\ref` / `\eqref` link `index` into `*out`.
///
/// # Safety
/// `formula` and `out` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_formula_link(
    formula: *const FcFormula,
    index: usize,
    out: *mut FcLink,
) -> bool {
    // SAFETY: caller contract.
    let (Some(f), Some(out)) = (unsafe { formula.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let (Some(l), Some(label)) = (f.snapshot.links().get(index), f.links.get(index)) else {
        return false;
    };
    *out = FcLink {
        label: label.as_ptr(),
        defined: l.defined,
        x: em_to_f32(l.u),
        y: -em_to_f32(em_add(l.v, l.ascent)),
        width: em_to_f32(l.width),
        height: em_to_f32(em_add(l.ascent, l.descent)),
    };
    true
}

/// Collects deduplicated vector outlines of distinct `shape_id`s in `formula`.
///
/// # Safety
/// `formula` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_shape_outlines(formula: *const FcFormula) -> *mut FcShapeOutlines {
    // SAFETY: caller contract.
    let Some(f) = (unsafe { formula.as_ref() }) else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(FcShapeOutlines::from_tape(
        &f.tape,
        &formula_core::bundled_font(),
    )))
}

/// Number of distinct outlines in `outlines`.
///
/// # Safety
/// `outlines` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_shape_outlines_count(outlines: *const FcShapeOutlines) -> usize {
    // SAFETY: caller contract.
    unsafe { outlines.as_ref() }.map_or(0, |o| o.ids.len())
}

/// Reads outline `index` into `*shape_id` and `*out`.
///
/// # Safety
/// `outlines`, `shape_id`, and `out` must be NULL or valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_shape_outlines_get(
    outlines: *const FcShapeOutlines,
    index: usize,
    shape_id: *mut u16,
    out: *mut FcFill,
) -> bool {
    // SAFETY: caller contract.
    let (Some(o), Some(out)) = (unsafe { outlines.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let Some(&id) = o.ids.get(index) else {
        return false;
    };
    // SAFETY: caller contract.
    if let Some(sid) = unsafe { shape_id.as_mut() } {
        *sid = id;
    }
    let vs = o.verb_start[index];
    let ve = o.verb_start[index + 1];
    let cs = o.coord_start[index];
    let ce = o.coord_start[index + 1];
    let v_slice = &o.verbs[vs..ve];
    let c_slice = &o.coords[cs..ce];
    *out = FcFill {
        verb_count: v_slice.len(),
        verbs: v_slice.as_ptr(),
        coord_count: c_slice.len(),
        coords: c_slice.as_ptr(),
        has_color: false,
        color: FcColor::default(),
    };
    true
}

/// Finds the index of `shape_id`'s outline, or `usize::MAX` (`SIZE_MAX`).
///
/// # Safety
/// `outlines` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_shape_outlines_find(
    outlines: *const FcShapeOutlines,
    shape_id: u16,
) -> usize {
    // SAFETY: caller contract.
    let Some(o) = (unsafe { outlines.as_ref() }) else {
        return usize::MAX;
    };
    o.ids.binary_search(&shape_id).unwrap_or(usize::MAX)
}

/// Releases an `FcShapeOutlines` handle.
///
/// # Safety
/// `outlines` must be NULL or a live pointer returned by `fc_shape_outlines` / `fc_session_outlines`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_shape_outlines_free(outlines: *mut FcShapeOutlines) {
    if !outlines.is_null() {
        // SAFETY: caller contract.
        drop(unsafe { Box::from_raw(outlines) });
    }
}

/// Splits an in-line formula at allowed line-break opportunities.
///
/// # Safety
/// `latex_utf8` must be NUL-terminated, `options` NULL or valid, and `out` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_latex_segments(
    latex_utf8: *const c_char,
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
    let src = match unsafe { read_c_str(latex_utf8) } {
        Ok(src) => src,
        Err(st) => return st,
    };
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(st) => return st,
    };
    match formula_core::render_latex_segments(src, &formula_core::bundled_font(), &options) {
        Ok(segs) => {
            let v = segs
                .into_iter()
                .map(|s| {
                    (
                        FcFormula::new(s.snapshot, src),
                        s.penalty,
                        s.glue_after,
                        s.pre_break.map(|p| FcFormula::new(p, src)),
                    )
                })
                .collect();
            *out = Box::into_raw(Box::new(FcSegments(v)));
            FcStatus::Ok
        }
        Err(e) => {
            set_error(e.to_string());
            status_of_error(&e)
        }
    }
}

/// Number of segments in `segments`.
///
/// # Safety
/// `segments` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_count(segments: *const FcSegments) -> usize {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }.map_or(0, |s| s.0.len())
}

/// Borrowed `FcFormula` for segment `index` (owned by `segments`).
///
/// # Safety
/// `segments` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_formula(
    segments: *const FcSegments,
    index: usize,
) -> *const FcFormula {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .map_or(ptr::null(), |(f, ..)| ptr::from_ref(f))
}

/// Break penalty after segment `index`.
///
/// # Safety
/// `segments` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_penalty(segments: *const FcSegments, index: usize) -> i32 {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .map_or(10000, |&(_, p, ..)| p)
}

/// Discardable glue (em) after segment `index`.
///
/// # Safety
/// `segments` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_glue_after(segments: *const FcSegments, index: usize) -> f32 {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .map_or(0.0, |&(_, _, g, _)| g)
}

/// Optional discretionary pre-break `FcFormula` for segment `index`.
///
/// # Safety
/// `segments` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_pre_break(
    segments: *const FcSegments,
    index: usize,
) -> *const FcFormula {
    // SAFETY: caller contract.
    unsafe { segments.as_ref() }
        .and_then(|s| s.0.get(index))
        .and_then(|(_, _, _, pre)| pre.as_ref())
        .map_or(ptr::null(), ptr::from_ref)
}

/// Releases an `FcSegments` handle.
///
/// # Safety
/// `segments` must be NULL or a live pointer from `fc_render_latex_segments`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_segments_free(segments: *mut FcSegments) {
    if !segments.is_null() {
        // SAFETY: caller contract.
        drop(unsafe { Box::from_raw(segments) });
    }
}

/// Renders a multi-formula document with shared labels and equation numbering.
///
/// # Safety
/// `latex_utf8` must point to `count` valid NUL-terminated strings (when `count > 0`),
/// `styles` NULL or `count` styles, `options` NULL or valid, and `out` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_render_document(
    latex_utf8: *const *const c_char,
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
    if count > 0 && latex_utf8.is_null() {
        set_error("null argument".into());
        return FcStatus::InvalidArgument;
    }
    // SAFETY: caller contract.
    let options = match unsafe { to_options(options) } {
        Ok(options) => options,
        Err(st) => return st,
    };
    let mut formulas = Vec::with_capacity(count);
    if count > 0 {
        // SAFETY: caller contract.
        let ptrs = unsafe { std::slice::from_raw_parts(latex_utf8, count) };
        let style_slice = if styles.is_null() {
            None
        } else {
            // SAFETY: caller contract.
            Some(unsafe { std::slice::from_raw_parts(styles, count) })
        };
        for (i, &p) in ptrs.iter().enumerate() {
            // SAFETY: caller contract.
            let src = match unsafe { read_c_str(p) } {
                Ok(s) => s,
                Err(st) => return st,
            };
            let st = match style_slice.map(|sl| sl[i]) {
                Some(FcStyle::Text) => Style::Text,
                Some(FcStyle::Display) => Style::Display,
                None => options.style,
            };
            formulas.push((src, st));
        }
    }
    // Validate options up front if count == 0 so invalid options still return InvalidArgument.
    if count == 0
        && let Err(e) = formula_core::render_latex("", &formula_core::bundled_font(), &options)
        && matches!(e, Error::Options(_))
    {
        set_error(e.to_string());
        return FcStatus::InvalidArgument;
    }

    let rendered =
        formula_core::render_document_recover(&formulas, &formula_core::bundled_font(), &options);
    if let Some(Err(Error::Options(msg))) = rendered.first() {
        set_error(format!("render options: {msg}"));
        return FcStatus::InvalidArgument;
    }
    let entries = rendered
        .into_iter()
        .zip(&formulas)
        .map(|(res, &(src, _))| match res {
            Ok(formula_core::Rendered {
                snapshot,
                error: None,
            }) => (FcStatus::Ok, Some(FcFormula::new(snapshot, src)), None),
            Ok(formula_core::Rendered {
                snapshot,
                error: Some(e),
            }) => (
                FcStatus::Recovered,
                Some(FcFormula::new(snapshot, src)),
                Some(c_string(&e.to_string())),
            ),
            Err(e) => (status_of_error(&e), None, Some(c_string(&e.to_string()))),
        })
        .collect();
    *out = Box::into_raw(Box::new(FcDocument(entries)));
    FcStatus::Ok
}

/// Number of formulas in `doc`.
///
/// # Safety
/// `doc` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_count(doc: *const FcDocument) -> usize {
    // SAFETY: caller contract.
    unsafe { doc.as_ref() }.map_or(0, |d| d.0.len())
}

/// Status of formula `index` in `doc`.
///
/// # Safety
/// `doc` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_status(doc: *const FcDocument, index: usize) -> FcStatus {
    // SAFETY: caller contract.
    unsafe { doc.as_ref() }
        .and_then(|d| d.0.get(index))
        .map_or(FcStatus::InvalidArgument, |&(st, ..)| st)
}

/// Borrowed `FcFormula` for formula `index` in `doc`, or NULL if it failed.
///
/// # Safety
/// `doc` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_formula(
    doc: *const FcDocument,
    index: usize,
) -> *const FcFormula {
    // SAFETY: caller contract.
    unsafe { doc.as_ref() }
        .and_then(|d| d.0.get(index))
        .and_then(|(_, f, _)| f.as_ref())
        .map_or(ptr::null(), ptr::from_ref)
}

/// Error string for formula `index` in `doc`, or NULL if rendered cleanly.
///
/// # Safety
/// `doc` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_error(doc: *const FcDocument, index: usize) -> *const c_char {
    // SAFETY: caller contract.
    unsafe { doc.as_ref() }
        .and_then(|d| d.0.get(index))
        .and_then(|(_, _, err)| err.as_ref())
        .map_or(ptr::null(), |s| s.as_ptr())
}

/// Releases an `FcDocument` handle.
///
/// # Safety
/// `doc` must be NULL or a live pointer from `fc_render_document`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_document_free(doc: *mut FcDocument) {
    if !doc.is_null() {
        // SAFETY: caller contract.
        drop(unsafe { Box::from_raw(doc) });
    }
}

// ============================================================================
// Incremental Session & Spatial Queries (C ABI)
// ============================================================================

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcMathMode {
    Disp = 0,
    Inline = 1,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FcFlatOp {
    FillRect = 0,
    StrokeRect = 1,
    DrawChar = 2,
    DrawLine = 3,
    FillContour = 4,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcBounds {
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
    pub ink_start: i32,
    pub ink_end: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcFlatCmd {
    pub op: u8,
    pub slot: u8,
    pub dir_mask: u8,
    pub dashed: u8,
    pub paint_kind: u8,
    pub theme_slot: u8,
    pub shape_id: u16,
    pub fixed_color: u32,
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
    pub thickness: i32,
    pub scale: i32,
    pub codepoint: u32,
    pub step_start: u32,
    pub step_count: u32,
    pub src_start: u32,
    pub src_end: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcPathStep {
    pub verb: u8,
    pub reserved0: u8,
    pub reserved1: u8,
    pub reserved2: u8,
    pub u1: i32,
    pub v1: i32,
    pub u2: i32,
    pub v2: i32,
    pub u: i32,
    pub v: i32,
}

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

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FcRectBox {
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub extent_v: i32,
}

/// Stateful incremental Composition IR session for C/C++/C# hosts.
#[derive(Debug)]
pub struct FcSession {
    inner: formula_core::Session,
    core_tape: RenderTape,
    ffi_cmds: Vec<FcFlatCmd>,
    ffi_steps: Vec<FcPathStep>,
    sel_buf: Vec<FcRectBox>,
}

impl FcSession {
    fn sync_tape(&mut self) {
        self.inner.snapshot().emit_tape_into(&mut self.core_tape);
        self.ffi_cmds.clear();
        self.ffi_cmds
            .extend(self.core_tape.as_slice().iter().map(convert_flat_cmd));
        self.ffi_steps.clear();
        self.ffi_steps
            .extend(self.core_tape.steps().iter().map(convert_path_step));
    }
}

fn map_math_mode(mode: FcMathMode) -> formula_core::MathMode {
    match mode {
        FcMathMode::Disp => formula_core::MathMode::Disp,
        FcMathMode::Inline => formula_core::MathMode::Inline,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fc_session_create(mode: FcMathMode) -> *mut FcSession {
    clear_error();
    let opts = formula_core::SessionOpts {
        mode: map_math_mode(mode),
        ..Default::default()
    };
    let mut sess = FcSession {
        inner: formula_core::Session::new(opts),
        core_tape: RenderTape::reserved(32),
        ffi_cmds: Vec::new(),
        ffi_steps: Vec::new(),
        sel_buf: Vec::new(),
    };
    sess.sync_tape();
    Box::into_raw(Box::new(sess))
}

/// Creates an `FcSession` initialized with `utf8_src`.
///
/// # Safety
/// `utf8_src` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_source(
    utf8_src: *const c_char,
    mode: FcMathMode,
) -> *mut FcSession {
    clear_error();
    // SAFETY: caller contract.
    let Ok(src) = (unsafe { read_c_str(utf8_src) }) else {
        return ptr::null_mut();
    };
    let opts = formula_core::SessionOpts {
        mode: map_math_mode(mode),
        ..Default::default()
    };
    let mut sess = FcSession {
        inner: formula_core::Session::with_text(src, opts),
        core_tape: RenderTape::reserved(32),
        ffi_cmds: Vec::new(),
        ffi_steps: Vec::new(),
        sel_buf: Vec::new(),
    };
    sess.sync_tape();
    Box::into_raw(Box::new(sess))
}

/// Releases an `FcSession`.
///
/// # Safety
/// `session` must be NULL or a live `FcSession` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_free(session: *mut FcSession) {
    if !session.is_null() {
        // SAFETY: caller contract.
        drop(unsafe { Box::from_raw(session) });
    }
}

/// Replaces the entire source buffer of `session`.
///
/// # Safety
/// `session` must be a valid live `FcSession` pointer and `utf8_src` a valid UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_reset(
    session: *mut FcSession,
    utf8_src: *const c_char,
) -> FcStatus {
    clear_error();
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_mut() }) else {
        set_error("null session".into());
        return FcStatus::InvalidArgument;
    };
    // SAFETY: caller contract.
    let src = match unsafe { read_c_str(utf8_src) } {
        Ok(s) => s,
        Err(st) => return st,
    };
    sess.inner.set_source(src);
    sess.sync_tape();
    FcStatus::Ok
}

/// Applies an incremental UTF-8 edit `[start_utf8, end_utf8)` -> `insert_utf8`.
///
/// # Safety
/// `session` must be a valid live `FcSession` pointer and `insert_utf8` a valid UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_edit(
    session: *mut FcSession,
    start_utf8: usize,
    end_utf8: usize,
    insert_utf8: *const c_char,
) -> FcStatus {
    clear_error();
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_mut() }) else {
        set_error("null session".into());
        return FcStatus::InvalidArgument;
    };
    // SAFETY: caller contract.
    let ins = match unsafe { read_c_str(insert_utf8) } {
        Ok(s) => s,
        Err(st) => return st,
    };
    sess.inner.edit(formula_core::Edit {
        delete: start_utf8..end_utf8,
        insert: ins,
    });
    sess.sync_tape();
    FcStatus::Ok
}

/// Returns the fixed-point `FcBounds` of `session`'s active snapshot.
///
/// # Safety
/// `session` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_bounds(session: *const FcSession) -> FcBounds {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FcBounds::default();
    };
    let snap = sess.inner.snapshot();
    let b = snap.bounds();
    FcBounds {
        width: b.width,
        ascent: b.ascent,
        descent: b.descent,
        ink_start: snap.ink_start(),
        ink_end: snap.ink_end(),
    }
}

/// Returns incremental reuse counters from the most recent compile or `fc_session_edit`.
///
/// # Safety
/// `session` must be NULL or valid.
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

/// Returns a pointer to the contiguous flat `FcFlatCmd` slice owned by `session`.
///
/// # Safety
/// `session` and `out_count` must be NULL or valid pointers.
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
        *c = sess.ffi_cmds.len();
    }
    sess.ffi_cmds.as_ptr()
}

/// Returns a pointer to the contiguous `FcPathStep` slice owned by `session`.
///
/// # Safety
/// `session` and `out_count` must be NULL or valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_steps(
    session: *const FcSession,
    out_count: *mut usize,
) -> *const FcPathStep {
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
        *c = sess.ffi_steps.len();
    }
    sess.ffi_steps.as_ptr()
}

/// Collects deduplicated outlines of distinct `shape_id`s in `session`'s active tape.
///
/// # Safety
/// `session` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_outlines(session: *const FcSession) -> *mut FcShapeOutlines {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(FcShapeOutlines::from_tape(
        &sess.core_tape,
        sess.inner.font(),
    )))
}

/// Performs a spatial hit-test at `(u, v)` (`u` right, `v` up in `EmUnit`).
///
/// # Safety
/// `session` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_hit(session: *const FcSession, u: i32, v: i32) -> FcHitOutcome {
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

/// Returns the scaled `FcCaretBox` at `offset` (`side`: `0` = `Upstream`, `1` = `Downstream`).
///
/// # Safety
/// `session` must be NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_caret(
    session: *const FcSession,
    offset: usize,
    side: u8,
) -> FcCaretBox {
    // SAFETY: caller contract.
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FcCaretBox::default();
    };
    let c_side =
        formula_core::CaretSide::from_u8(side).unwrap_or(formula_core::CaretSide::Downstream);
    let c = sess.inner.snapshot().caret_rect(offset, c_side);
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
/// `session` and `out_count` must be NULL or valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fc_session_selection(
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
    fn pod_sizes_match_c_header() {
        assert_eq!(size_of::<FcFlatCmd>(), 60);
        assert_eq!(size_of::<FcPathStep>(), 28);
    }

    #[test]
    fn incremental_session_c_abi_round_trip() {
        // SAFETY: all pointers are valid C literals or live handles freed once at the end.
        unsafe {
            let sess = fc_session_source(c"\\frac{a + b}{c + d}".as_ptr(), FcMathMode::Disp);
            assert!(!sess.is_null());
            let b0 = fc_session_bounds(sess);
            assert!(b0.width > 0 && b0.ascent > 0 && b0.descent > 0 && b0.ink_end >= b0.width);

            let mut count = 0usize;
            let tape_ptr = fc_session_tape(sess, &mut count);
            assert!(count >= 5 && !tape_ptr.is_null());

            let outlines = fc_session_outlines(sess);
            assert!(!outlines.is_null() && fc_shape_outlines_count(outlines) >= 4);
            fc_shape_outlines_free(outlines);

            assert_eq!(fc_session_edit(sess, 6, 7, c"x_1".as_ptr()), FcStatus::Ok);
            let st = fc_session_stats(sess);
            assert!(st.cst_reused >= 1);
            assert!(st.frame_hits >= 2);

            let caret = fc_session_caret(sess, 6, 1);
            assert!(caret.scale > 0);
            let hit = fc_session_hit(sess, caret.u + 1000, caret.v_base + 5000);
            assert!(hit.utf8_offset <= 22);

            let mut sel_count = 0usize;
            let sel_ptr = fc_session_selection(sess, 6, 9, &mut sel_count);
            assert!(sel_count >= 1 && !sel_ptr.is_null());

            fc_session_free(sess);
        }
    }

    #[test]
    fn formula_round_trip_tape_and_outlines() {
        // SAFETY: valid C literals and live handles freed once.
        unsafe {
            let mut f = ptr::null_mut();
            let display = FcRenderOptions {
                style: FcStyle::Display,
                ..OPTIONS
            };
            let st = fc_render_latex(
                c"\\frac{ab}{\\cancel{c}} \\color{red}{d}".as_ptr(),
                &display,
                &mut f,
            );
            assert_eq!(st, FcStatus::Ok);
            assert!(fc_last_error_message().is_null());

            let m = fc_formula_metrics(f);
            assert!(m.width > 0.0 && m.ink_left <= 0.0 && m.ink_right >= m.width);
            let b = fc_formula_bounds(f);
            assert!(b.width > 0 && b.ink_end >= b.width);

            let mut cmd_count = 0usize;
            let cmds_ptr = fc_formula_tape(f, &mut cmd_count);
            let cmds = std::slice::from_raw_parts(cmds_ptr, cmd_count);
            assert!(cmds.iter().any(|c| c.op == FcFlatOp::FillRect as u8));
            assert!(
                cmds.iter()
                    .any(|c| c.op == FcFlatOp::DrawChar as u8 && c.shape_id != 0)
            );
            assert!(cmds.iter().any(|c| c.paint_kind != 0));

            let mut byte_len = 0usize;
            let bytes =
                std::slice::from_raw_parts(fc_formula_tape_bytes(f, &mut byte_len), byte_len);
            assert_eq!(&bytes[..4], b"FCTP");

            let o = fc_shape_outlines(f);
            assert!(fc_shape_outlines_count(o) >= 3);
            for c in cmds {
                if c.op == FcFlatOp::DrawChar as u8 && c.shape_id != 0 {
                    let idx = fc_shape_outlines_find(o, c.shape_id);
                    assert_ne!(idx, usize::MAX);
                    let mut sid = 0u16;
                    let mut fill = std::mem::zeroed::<FcFill>();
                    assert!(fc_shape_outlines_get(o, idx, &mut sid, &mut fill));
                    assert_eq!(sid, c.shape_id);
                    assert!(fill.verb_count > 0);
                }
            }
            fc_shape_outlines_free(o);

            let alt = CStr::from_ptr(fc_formula_alt_text(f));
            assert_eq!(
                alt.to_str().unwrap(),
                "\\frac{ab}{\\cancel{c}} \\color{red}{d}"
            );
            fc_formula_free(f);

            let mut len = 0;
            let data = fc_bundled_font_data(&mut len);
            assert!(len > 100_000);
            assert_eq!(std::slice::from_raw_parts(data, 4), b"OTTO");
            let fm = fc_bundled_font_metrics();
            assert!((fm.axis_height - 0.25).abs() < 1e-6);
        }
    }

    #[test]
    fn segments_noerrors_and_documents() {
        // SAFETY: valid C literals and live handles freed once.
        unsafe {
            let mut segs = ptr::null_mut();
            assert_eq!(
                fc_render_latex_segments(c"a+b=c".as_ptr(), ptr::null(), &mut segs),
                FcStatus::Ok
            );
            assert_eq!(fc_segments_count(segs), 3);
            let penalties: Vec<i32> = (0..3).map(|i| fc_segments_penalty(segs, i)).collect();
            assert_eq!(penalties, [700, 500, 10000]);
            assert!(!fc_segments_formula(segs, 0).is_null());
            assert!(fc_segments_glue_after(segs, 0) > 0.0);
            fc_segments_free(segs);

            let names = [c"noerrors".as_ptr()];
            let opts = FcRenderOptions {
                packages: names.as_ptr(),
                package_count: 1,
                ..OPTIONS
            };
            let mut f = ptr::null_mut();
            assert_eq!(
                fc_render_latex(c"\\frac{a}".as_ptr(), &opts, &mut f),
                FcStatus::ParseError
            );
            assert_eq!(
                fc_render_latex_recover(c"\\frac{a}".as_ptr(), &opts, &mut f),
                FcStatus::Recovered
            );
            assert!(!f.is_null());
            fc_formula_free(f);

            let label = FcLabel {
                name: c"earlier".as_ptr(),
                reference: c"7".as_ptr(),
            };
            let doc_opts = FcRenderOptions {
                style: FcStyle::Display,
                max_width: 20.0,
                tags: FcTagMode::Ams,
                equation_counter: 2,
                labels: &label,
                label_count: 1,
                ..OPTIONS
            };
            let sources = [
                c"\\eqref{b}".as_ptr(),
                c"y \\tag{B} \\label{b}".as_ptr(),
                c"z \\tag{C} \\label{b}".as_ptr(),
            ];
            let mut doc = ptr::null_mut();
            assert_eq!(
                fc_render_document(sources.as_ptr(), ptr::null(), 3, &doc_opts, &mut doc),
                FcStatus::Ok
            );
            assert_eq!(fc_document_count(doc), 3);
            let first = fc_document_formula(doc, 0);
            let mut link = std::mem::zeroed::<FcLink>();
            assert!(fc_formula_link(first, 0, &mut link) && link.defined);
            assert_eq!(fc_document_status(doc, 2), FcStatus::DuplicateLabel);
            fc_document_free(doc);
        }
    }
}
