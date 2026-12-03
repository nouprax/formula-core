//! Platform-independent Composition IR.
//!
//! All coordinates and dimensions use deterministic 16.16 fixed-point em units
//! ([`EmUnit`], where [`ONE_EM`] = `65_536`), eliminating floating-point
//! associativity drift across platforms and incremental edits.
//!
//! Coordinate convention:
//! - Every [`Frame`] uses local origin `(0, 0)` at the intersection of its left
//!   reference edge and its mathematical baseline.
//! - Horizontal `u` (`du`) increases rightward.
//! - Vertical `v` (`dv`) increases upward from the baseline.

use std::sync::Arc;

/// Format version of the Composition IR and binary tape/outline encodings.
pub const IR_VERSION: u32 = 1;

/// Deterministic 16.16 fixed-point em unit (`1 em == 65_536`).
pub type EmUnit = i32;

/// One em in 16.16 fixed-point units (`2^16`).
pub const ONE_EM: EmUnit = 65_536;

/// Half of one em in 16.16 fixed-point units (`0.5 em`).
pub const HALF_EM: EmUnit = 32_768;

/// One TeX point (`0.1 em` at 10pt nominal design size) in [`EmUnit`].
pub const ONE_PT: EmUnit = 6_554;

/// TeX `\maxdimen` (`16383.99999 pt` ≈ `1638.4 em`) in [`EmUnit`].
pub const MAX_DIMEN: EmUnit = 107_374_182;

/// Upper clamp bound (`20 * MAX_DIMEN`, well within `i32::MAX`) preventing
/// fixed-point wraparound on adversarial dimensions.
const CLAMP_BOUND: i64 = 20 * (MAX_DIMEN as i64);

/// Clamps an `i64` fixed-point intermediate into safe [`EmUnit`] bounds.
#[inline]
pub const fn em_clamp(val: i64) -> EmUnit {
    if val > CLAMP_BOUND {
        CLAMP_BOUND as EmUnit
    } else if val < -CLAMP_BOUND {
        (-CLAMP_BOUND) as EmUnit
    } else {
        val as EmUnit
    }
}

/// Saturating / clamped addition in [`EmUnit`].
#[inline]
pub const fn em_add(a: EmUnit, b: EmUnit) -> EmUnit {
    em_clamp(a as i64 + b as i64)
}

/// Saturating / clamped subtraction in [`EmUnit`].
#[inline]
pub const fn em_sub(a: EmUnit, b: EmUnit) -> EmUnit {
    em_clamp(a as i64 - b as i64)
}

/// Symmetric fixed-point multiplication `(a * b) / ONE_EM` using 64-bit intermediates.
#[inline]
pub const fn em_mul(a: EmUnit, b: EmUnit) -> EmUnit {
    let prod = (a as i64) * (b as i64);
    let rounded = if prod >= 0 {
        (prod + 32_768) / 65_536
    } else {
        (prod - 32_768) / 65_536
    };
    em_clamp(rounded)
}

/// Symmetric fixed-point division `(num * ONE_EM) / den` using 64-bit intermediates.
#[inline]
pub const fn em_div(num: EmUnit, den: EmUnit) -> EmUnit {
    if den == 0 {
        return 0;
    }
    let scaled = (num as i64) * 65_536;
    let d = den as i64;
    let half = d.abs() / 2;
    let rounded = if (scaled >= 0) == (d > 0) {
        (scaled + if d > 0 { half } else { -half }) / d
    } else {
        (scaled - if d > 0 { half } else { -half }) / d
    };
    em_clamp(rounded)
}

/// Exact integer rational scaling `(val * num) / den` with symmetric rounding.
#[inline]
pub const fn em_ratio(val: EmUnit, num: i64, den: i64) -> EmUnit {
    if den == 0 {
        return 0;
    }
    let prod = (val as i64) * num;
    let half = den.abs() / 2;
    let rounded = if (prod >= 0) == (den > 0) {
        (prod + if den > 0 { half } else { -half }) / den
    } else {
        (prod - if den > 0 { half } else { -half }) / den
    };
    em_clamp(rounded)
}

/// Converts a font-design integer value in `units_per_em` directly to [`EmUnit`]
/// using exact 64-bit integer rounding.
#[inline]
pub const fn em_from_font_units(units: i32, units_per_em: u16) -> EmUnit {
    if units_per_em == 0 {
        return 0;
    }
    em_ratio(ONE_EM, units as i64, units_per_em as i64)
}

/// Converts a floating-point `em` quantity to [`EmUnit`] (for legacy/option boundaries).
#[inline]
pub fn em_from_f32(em: f32) -> EmUnit {
    if !em.is_finite() {
        return 0;
    }
    let clamped = em.clamp(-32_000.0, 32_000.0);
    em_clamp((clamped as f64 * 65_536.0).round() as i64)
}

/// Converts [`EmUnit`] to floating-point `em` (`val / 65536.0`) for host rasterization.
#[inline]
pub fn em_to_f32(val: EmUnit) -> f32 {
    val as f32 / (ONE_EM as f32)
}

/// Intrinsic baseline-relative box metrics in [`EmUnit`].
///
/// `ascent` extends upward above `(0, 0)` and `descent` extends downward below
/// `(0, 0)` (normal below-baseline depth has `descent >= 0`).
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Bounds {
    pub width: EmUnit,
    pub ascent: EmUnit,
    pub descent: EmUnit,
}

impl Bounds {
    pub const ZERO: Self = Self {
        width: 0,
        ascent: 0,
        descent: 0,
    };

    #[inline]
    pub const fn new(width: EmUnit, ascent: EmUnit, descent: EmUnit) -> Self {
        Self {
            width,
            ascent,
            descent,
        }
    }

    /// Total vertical span (`ascent + descent`).
    #[inline]
    pub const fn extent_v(self) -> EmUnit {
        em_add(self.ascent, self.descent)
    }
}

/// KaTeX / MathJax split-font slot identifier.
///
/// Host renderers never parse OpenType `MATH` tables; `formula-core` resolves
/// exact font slots, character/piece codepoints, and 16.16 scale factors.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FontSlot {
    #[default]
    MainRegular = 0,
    MainBold = 1,
    MainItalic = 2,
    MainBoldItalic = 3,
    MathItalic = 4,
    MathBoldItalic = 5,
    Size1Regular = 6,
    Size2Regular = 7,
    Size3Regular = 8,
    Size4Regular = 9,
    AmsRegular = 10,
    CalRegular = 11,
    CalBold = 12,
    FrakRegular = 13,
    FrakBold = 14,
    SansRegular = 15,
    SansBold = 16,
    SansItalic = 17,
    MonoRegular = 18,
    ScriptRegular = 19,
    TextFallback = 20,
}

impl FontSlot {
    /// Converts a raw `u8` discriminant back to [`FontSlot`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::MainRegular,
            1 => Self::MainBold,
            2 => Self::MainItalic,
            3 => Self::MainBoldItalic,
            4 => Self::MathItalic,
            5 => Self::MathBoldItalic,
            6 => Self::Size1Regular,
            7 => Self::Size2Regular,
            8 => Self::Size3Regular,
            9 => Self::Size4Regular,
            10 => Self::AmsRegular,
            11 => Self::CalRegular,
            12 => Self::CalBold,
            13 => Self::FrakRegular,
            14 => Self::FrakBold,
            15 => Self::SansRegular,
            16 => Self::SansBold,
            17 => Self::SansItalic,
            18 => Self::MonoRegular,
            19 => Self::ScriptRegular,
            20 => Self::TextFallback,
            _ => return None,
        })
    }
}

/// Host-themeable semantic color design-token slot.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ThemeSlot {
    #[default]
    InkPrimary = 0,
    InkMuted = 1,
    ErrorStroke = 2,
    ErrorSurface = 3,
    TokenRed = 4,
    TokenBlue = 5,
    TokenGreen = 6,
    TokenOrange = 7,
    TokenPurple = 8,
    TokenCyan = 9,
    TokenYellow = 10,
    TokenNeutral = 11,
}

impl ThemeSlot {
    /// Converts a raw `u8` discriminant back to [`ThemeSlot`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::InkPrimary,
            1 => Self::InkMuted,
            2 => Self::ErrorStroke,
            3 => Self::ErrorSurface,
            4 => Self::TokenRed,
            5 => Self::TokenBlue,
            6 => Self::TokenGreen,
            7 => Self::TokenOrange,
            8 => Self::TokenPurple,
            9 => Self::TokenCyan,
            10 => Self::TokenYellow,
            11 => Self::TokenNeutral,
            _ => return None,
        })
    }
    /// Canonical default sRGB `(r, ch2, b, a)` fallback for hosts without a custom theme map.
    #[inline]
    pub const fn default_channels(self) -> (u8, u8, u8, u8) {
        match self {
            Self::InkPrimary => (0, 0, 0, 255),
            Self::InkMuted => (128, 128, 128, 160),
            Self::ErrorStroke => (255, 0, 0, 255),
            Self::ErrorSurface => (255, 255, 0, 255),
            Self::TokenRed => (255, 0, 0, 255),
            Self::TokenBlue => (0, 0, 255, 255),
            Self::TokenGreen => (0, 128, 0, 255),
            Self::TokenOrange => (255, 165, 0, 255),
            Self::TokenPurple => (128, 0, 128, 255),
            Self::TokenCyan => (0, 255, 255, 255),
            Self::TokenYellow => (255, 255, 0, 255),
            Self::TokenNeutral => (0, 0, 0, 255),
        }
    }
}

/// Theme-adaptive paint specification for formula ink, surfaces, and borders.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PaintToken {
    /// Zero-overhead default: inherit parent ink (or no fill for surfaces).
    #[default]
    Inherit,
    /// Host maps [`ThemeSlot`] to platform UI color / CSS variable.
    Semantic(ThemeSlot),
    /// Explicit sRGB literal `(r, g, b, a)` (e.g. `\textcolor{#1A2B3C}{...}`).
    FixedSrgb(u8, u8, u8, u8),
}

impl PaintToken {
    /// Resolves `self` against an enclosing `inherited` ink token.
    #[inline]
    pub const fn resolve(self, inherited: PaintToken) -> PaintToken {
        match self {
            PaintToken::Inherit => inherited,
            explicit => explicit,
        }
    }

    /// Returns `true` when this token carries an explicit non-inherited paint.
    #[inline]
    pub const fn is_explicit(self) -> bool {
        !matches!(self, PaintToken::Inherit)
    }

    /// Resolves explicit paint to canonical sRGB `(r, ch2, b, a)`, or `None` when inherited.
    #[inline]
    pub const fn default_channels(self) -> Option<(u8, u8, u8, u8)> {
        match self {
            Self::Inherit => None,
            Self::Semantic(ThemeSlot::InkPrimary) => None,
            Self::Semantic(slot) => Some(slot.default_channels()),
            Self::FixedSrgb(r, ch2, b, a) => Some((r, ch2, b, a)),
        }
    }
}

/// Border stroke specification for `\boxed`, `\fbox`, `\fcolorbox`, `\bbox`, and error boxes.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BorderSpec {
    pub thickness: EmUnit,
    pub dashed: bool,
    pub ink: PaintToken,
}

/// Semantic role of a [`Frame`] in the Composition IR tree.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FrameRole {
    #[default]
    Row = 0,
    GroupScope = 1,
    Fraction = 2,
    Radical = 3,
    Scripts = 4,
    Delimited = 5,
    Accent = 6,
    Table = 7,
    TableCell = 8,
    Boxed = 9,
    TextRun = 10,
    ErrorBox = 11,
}

impl FrameRole {
    /// Converts a raw `u8` discriminant back to [`FrameRole`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::Row,
            1 => Self::GroupScope,
            2 => Self::Fraction,
            3 => Self::Radical,
            4 => Self::Scripts,
            5 => Self::Delimited,
            6 => Self::Accent,
            7 => Self::Table,
            8 => Self::TableCell,
            9 => Self::Boxed,
            10 => Self::TextRun,
            11 => Self::ErrorBox,
            _ => return None,
        })
    }
}

/// Origin-relative (`(0, 0)`), span-relative (`0..src_len`), immutable layout container.
#[derive(Clone, Debug, Eq)]
pub struct Frame {
    pub role: FrameRole,
    pub bounds: Bounds,
    /// Foreground ink override (`PaintToken::Inherit` if unchanged).
    pub ink: PaintToken,
    /// Background fill (`PaintToken::Inherit` when transparent; explicit for `\colorbox` / `ErrorSurface`).
    pub surface: PaintToken,
    /// Optional border stroke for `\boxed` / `\fcolorbox` / `ErrorBox`.
    pub border: Option<BorderSpec>,
    /// `true` if an interactive caret can land inside this frame's sequence.
    pub edit_zone: bool,
    pub items: Arc<[ChildItem]>,
}

impl PartialEq for Frame {
    fn eq(&self, other: &Self) -> bool {
        let mut stack: Vec<(&Frame, &Frame)> = vec![(self, other)];
        while let Some((a, b)) = stack.pop() {
            if std::ptr::eq(a, b) {
                continue;
            }
            if a.role != b.role
                || a.bounds != b.bounds
                || a.ink != b.ink
                || a.surface != b.surface
                || a.border != b.border
                || a.edit_zone != b.edit_zone
                || a.items.len() != b.items.len()
            {
                return false;
            }
            if Arc::ptr_eq(&a.items, &b.items) {
                continue;
            }
            for (ca, cb) in a.items.iter().zip(b.items.iter()) {
                if ca.du != cb.du
                    || ca.dv != cb.dv
                    || ca.rel_src_start != cb.rel_src_start
                    || ca.src_len != cb.src_len
                {
                    return false;
                }
                match (&ca.content, &cb.content) {
                    (IrElement::SubFrame(fa), IrElement::SubFrame(fb)) => {
                        if !Arc::ptr_eq(fa, fb) {
                            stack.push((fa, fb));
                        }
                    }
                    (IrElement::SubFrame(_), _) | (_, IrElement::SubFrame(_)) => return false,
                    (ea, eb) => {
                        if ea != eb {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}

impl Frame {
    /// Blank frame at `(0, 0)` with zero bounds and no child items.
    pub fn blank(role: FrameRole, edit_zone: bool) -> Self {
        Self {
            role,
            bounds: Bounds::ZERO,
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone,
            items: Arc::from(&[][..]),
        }
    }
}

impl Drop for Frame {
    /// Iterative drop so deeply nested `Arc<Frame>` trees (up to 800+ levels)
    /// never overflow small thread stacks, without allocating or issuing atomic
    /// refcount operations on leaf/shallow frames.
    fn drop(&mut self) {
        if !self.items.iter().any(|c| {
            matches!(
                c.content,
                IrElement::SubFrame(ref sub)
                    if sub.items.iter().any(|g| matches!(g.content, IrElement::SubFrame(_)))
            )
        }) {
            return;
        }
        let Some(root_slice) = Arc::get_mut(&mut self.items) else {
            return;
        };
        let mut stack: Vec<Arc<Frame>> = Vec::new();
        for child in root_slice.iter_mut() {
            let has_nested = match &child.content {
                IrElement::SubFrame(sub) => {
                    Arc::strong_count(sub) == 1
                        && sub
                            .items
                            .iter()
                            .any(|g| matches!(g.content, IrElement::SubFrame(_)))
                }
                _ => false,
            };
            if has_nested
                && let IrElement::SubFrame(sub_arc) = std::mem::replace(
                    &mut child.content,
                    IrElement::CaretStop {
                        width: 0,
                        ascent: 0,
                        descent: 0,
                    },
                )
            {
                stack.push(sub_arc);
            }
        }
        while let Some(sub_arc) = stack.pop() {
            if let Ok(mut sub_frame) = Arc::try_unwrap(sub_arc)
                && let Some(inner_slice) = Arc::get_mut(&mut sub_frame.items)
            {
                for child in inner_slice.iter_mut() {
                    let has_nested = match &child.content {
                        IrElement::SubFrame(sub) => {
                            Arc::strong_count(sub) == 1
                                && sub
                                    .items
                                    .iter()
                                    .any(|g| matches!(g.content, IrElement::SubFrame(_)))
                        }
                        _ => false,
                    };
                    if has_nested
                        && let IrElement::SubFrame(next_arc) = std::mem::replace(
                            &mut child.content,
                            IrElement::CaretStop {
                                width: 0,
                                ascent: 0,
                                descent: 0,
                            },
                        )
                    {
                        stack.push(next_arc);
                    }
                }
            }
        }
    }
}

/// Positioned child inside a [`Frame`], using parent-relative offsets and UTF-8 spans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildItem {
    /// Parent-relative horizontal offset (`+` rightward).
    pub du: EmUnit,
    /// Parent-relative vertical baseline offset (`+` upward).
    pub dv: EmUnit,
    /// Parent-relative UTF-8 byte start.
    pub rel_src_start: u32,
    /// UTF-8 byte span length of this item.
    pub src_len: u32,
    pub content: IrElement,
}

/// Vector outline command verb in [`PathStep`] (`(u, v)` in [`EmUnit`], `u` right, `v` up).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PathVerb {
    #[default]
    MoveTo = 0,
    LineTo = 1,
    QuadTo = 2,
    CubicTo = 3,
    Close = 4,
}

impl PathVerb {
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::MoveTo,
            1 => Self::LineTo,
            2 => Self::QuadTo,
            3 => Self::CubicTo,
            4 => Self::Close,
            _ => return None,
        })
    }
}

/// Deterministic `#[repr(C)]` vector outline command in [`EmUnit`] (`u` right, `v` up).
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PathStep {
    pub verb: PathVerb,
    pub reserved: [u8; 3],
    pub u1: EmUnit,
    pub v1: EmUnit,
    pub u2: EmUnit,
    pub v2: EmUnit,
    pub u: EmUnit,
    pub v: EmUnit,
}

/// Minimal orthogonal visual/interactive IR primitives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IrElement {
    SubFrame(Arc<Frame>),
    CharAtom {
        slot: FontSlot,
        /// OpenType glyph/shape index in the active math font (`0` when unmapped/fallback).
        shape_id: u16,
        /// 16.16 scale factor (`ONE_EM` at text/display size, ~70% in script, etc.).
        scale: EmUnit,
        /// Font-slot mapped codepoint or extensible piece codepoint.
        codepoint: u32,
        /// Left ink extent relative to `(0, 0)` (`<= 0` when overhanging left).
        ink_start: EmUnit,
        /// Right ink extent relative to `(0, 0)` (`>= bounds.width` when overhanging right).
        ink_end: EmUnit,
        ink: PaintToken,
        bounds: Bounds,
    },
    /// Fraction bar, radical vinculum, `\overline`, `\underline`, or table rule.
    RuleBar {
        width: EmUnit,
        thickness: EmUnit,
        ink: PaintToken,
    },
    /// Diagonal strike / vector line (`\cancel`, `\bcancel`, `\xcancel`).
    SlantStroke {
        width: EmUnit,
        ascent: EmUnit,
        descent: EmUnit,
        thickness: EmUnit,
        /// Bit 0: bottom-left to top-right; Bit 1: top-left to bottom-right.
        dir_mask: u8,
        ink: PaintToken,
    },
    /// Filled vector contour (nonzero winding rule) for `\enclose` circles, rounded boxes,
    /// arrows, `\cancelto` vectors, and diagonal strike outlines.
    Contour {
        bounds: Bounds,
        steps: Arc<[PathStep]>,
        ink: PaintToken,
    },
    /// Zero-draw interactive anchor for empty boxes `{}` and cursor seams.
    CaretStop {
        width: EmUnit,
        ascent: EmUnit,
        descent: EmUnit,
    },
}

/// Diagonal stroke direction bit: bottom-left to top-right (`\cancel`).
pub const SLANT_UP: u8 = 0b01;
/// Diagonal stroke direction bit: top-left to bottom-right (`\bcancel`).
pub const SLANT_DOWN: u8 = 0b10;
/// Diagonal stroke direction mask: both diagonals (`\xcancel`).
pub const SLANT_CROSS: u8 = SLANT_UP | SLANT_DOWN;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_point_arithmetic_is_exact_and_symmetric() {
        assert_eq!(em_mul(ONE_EM, ONE_EM), ONE_EM);
        assert_eq!(em_mul(HALF_EM, HALF_EM), ONE_EM / 4);
        let a = 45_875; // ~0.7 em
        let b = -19_661; // ~-0.3 em
        assert_eq!(em_mul(a, b), -em_mul(a, -b));
        assert_eq!(em_div(ONE_EM, 2 * ONE_EM), HALF_EM);
        assert_eq!(em_ratio(ONE_EM, 3, 18), -em_ratio(-ONE_EM, 3, 18));
        assert_eq!(em_from_font_units(500, 1000), HALF_EM);
        assert_eq!(em_from_font_units(-250, 1000), -(ONE_EM / 4));
    }

    #[test]
    fn deep_frame_drop_is_stack_safe() {
        let thread = std::thread::Builder::new()
            .stack_size(256 << 10)
            .spawn(|| {
                let mut cur = Arc::new(Frame::blank(FrameRole::Row, true));
                for _ in 0..2_000 {
                    cur = Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: Bounds::new(ONE_EM, ONE_EM, 0),
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: true,
                        items: Arc::from([ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: 0,
                            src_len: 1,
                            content: IrElement::SubFrame(cur),
                        }]),
                    });
                }
                drop(cur);
            })
            .unwrap();
        thread.join().unwrap();
    }
}
