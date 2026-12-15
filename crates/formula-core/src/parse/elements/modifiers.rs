//! `NucleusModifier` elements (`^`, `_`, `'`, `\limits`, `\nolimits`, `\displaylimits`) (`ElementId` `80..100`).

use std::sync::Arc;

use crate::parse::LexAtomKind;
use crate::parse::element::{
    ElementAlgebra, ElementDispatch, ElementDoc, ElementId, ElementLspHooks, ElementRole,
    ElementSpec, LexMode, ModeMask, RoleTag, SemTokClass, TriggerPattern, TriggerSite,
    stacked_element,
};
use crate::parse::host::{AtomEntry, Host, ScopeStyle};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::semantic::{SemAtomClass, SemLimits, SemanticItem, SemanticKind, SemanticNode};
use crate::symbols::Kind as SymKind;

use super::{PKG_BASE, SLOT_ARG_0, make_sym_item, rebind_child};

const ID_SUPERSCRIPT: ElementId = ElementId(80);
const ID_SUBSCRIPT: ElementId = ElementId(81);
const ID_PRIME: ElementId = ElementId(82);
const ID_LIMITS: ElementId = ElementId(83);
const ID_NOLIMITS: ElementId = ElementId(84);
const ID_DISPLAYLIMITS: ElementId = ElementId(85);

fn empty_base_at(host: &Host<'_, '_>, at_rel: u32) -> AtomEntry {
    AtomEntry::plain((host.registry().hooks.empty_placeholder)(at_rel))
}

/// Unwraps transparent unframed `Boxed` (`\textcolor{red}{x_i}^2`) or single-item non-brace
/// `Row` (`\def\m{x_i} \m^2`) around `Scripts` so outer scripts merge onto the same `Scripts`
/// node and detect `DoubleExponent` / `DoubleSubscripts` identically to MathJax!
fn unpack_scripted_base(
    entry: AtomEntry,
) -> (
    SemanticItem,
    Option<SemanticItem>,
    Option<SemanticItem>,
    Option<SemanticItem>,
) {
    let prime_open = entry.prime_sup_open;
    let item = entry.item;

    if let SemanticKind::Scripts {
        base,
        sup,
        sub,
        is_prescript: false,
    } = &item.node.kind
    {
        let base_abs = SemanticItem {
            rel_src_start: item.rel_src_start.saturating_add(base.rel_src_start),
            src_len: base.src_len,
            node: Arc::clone(&base.node),
        };
        let sup_abs = sup.as_ref().map(|s| SemanticItem {
            rel_src_start: item.rel_src_start.saturating_add(s.rel_src_start),
            src_len: s.src_len,
            node: Arc::clone(&s.node),
        });
        let sub_abs = sub.as_ref().map(|s| SemanticItem {
            rel_src_start: item.rel_src_start.saturating_add(s.rel_src_start),
            src_len: s.src_len,
            node: Arc::clone(&s.node),
        });
        return (base_abs, sup_abs, sub_abs, prime_open);
    }

    // Peel non-brace 1-item `Row` or zero-border/zero-padding `Boxed` wrapping `Scripts`:
    let mut cur = &item.node;
    let mut acc_rel = 0u32;
    let mut peeled_row = false;
    #[derive(Copy, Clone)]
    struct TransparentBox {
        ink: crate::ir::PaintToken,
        surface: crate::ir::PaintToken,
        border_ink: crate::ir::PaintToken,
        border_thickness: crate::semantic::SemDim,
        border_dashed: bool,
        border_sides: u8,
        padding: crate::semantic::SemDim,
        placement: crate::semantic::ColPlacement,
        class: SemAtomClass,
    }
    let mut tbox: Option<TransparentBox> = None;

    loop {
        match &cur.kind {
            SemanticKind::Row {
                items,
                is_brace_scope: false,
                ..
            } if items.len() == 1 => {
                peeled_row = true;
                acc_rel = acc_rel.saturating_add(items[0].rel_src_start);
                cur = &items[0].node;
            }
            SemanticKind::Boxed {
                body,
                ink,
                surface,
                border_ink,
                border_thickness,
                border_dashed,
                border_sides,
                padding,
                width_override: None,
                placement,
                class,
            } if tbox.is_none() && border_thickness.value == 0 && padding.value == 0 => {
                tbox = Some(TransparentBox {
                    ink: *ink,
                    surface: *surface,
                    border_ink: *border_ink,
                    border_thickness: *border_thickness,
                    border_dashed: *border_dashed,
                    border_sides: *border_sides,
                    padding: *padding,
                    placement: *placement,
                    class: *class,
                });
                acc_rel = acc_rel.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            _ => break,
        }
    }

    if (peeled_row || tbox.is_some())
        && let SemanticKind::Scripts {
            base: inner_b,
            sup: inner_sup,
            sub: inner_sub,
            is_prescript: false,
        } = &cur.kind
    {
        let base_rel = acc_rel
            .saturating_add(inner_b.rel_src_start)
            .min(item.src_len);
        let base_len = inner_b.src_len.min(item.src_len.saturating_sub(base_rel));
        let reb_inner_b = SemanticItem {
            rel_src_start: base_rel,
            src_len: base_len,
            node: Arc::new(SemanticNode::new(base_len, inner_b.node.kind.clone())),
        };
        let wrapped_b = if let Some(tb) = tbox {
            SemanticItem {
                rel_src_start: item.rel_src_start,
                src_len: item.src_len,
                node: Arc::new(SemanticNode::new(
                    item.src_len,
                    SemanticKind::Boxed {
                        body: reb_inner_b,
                        ink: tb.ink,
                        surface: tb.surface,
                        border_ink: tb.border_ink,
                        border_thickness: tb.border_thickness,
                        border_dashed: tb.border_dashed,
                        border_sides: tb.border_sides,
                        padding: tb.padding,
                        width_override: None,
                        placement: tb.placement,
                        class: tb.class,
                    },
                )),
            }
        } else {
            SemanticItem {
                rel_src_start: item.rel_src_start,
                src_len: item.src_len,
                node: Arc::new(SemanticNode::new(
                    item.src_len,
                    SemanticKind::Row {
                        items: Arc::from([reb_inner_b]),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            }
        };
        let wrap_part = |part: &SemanticItem| -> SemanticItem {
            let part_rel = item
                .rel_src_start
                .saturating_add(acc_rel)
                .saturating_add(part.rel_src_start);
            if let Some(tb) = tbox {
                let inner_zero = SemanticItem {
                    rel_src_start: 0,
                    src_len: part.src_len,
                    node: Arc::clone(&part.node),
                };
                SemanticItem {
                    rel_src_start: part_rel,
                    src_len: part.src_len,
                    node: Arc::new(SemanticNode::new(
                        part.src_len,
                        SemanticKind::Boxed {
                            body: inner_zero,
                            ink: tb.ink,
                            surface: tb.surface,
                            border_ink: tb.border_ink,
                            border_thickness: tb.border_thickness,
                            border_dashed: tb.border_dashed,
                            border_sides: tb.border_sides,
                            padding: tb.padding,
                            width_override: None,
                            placement: tb.placement,
                            class: tb.class,
                        },
                    )),
                }
            } else {
                SemanticItem {
                    rel_src_start: part_rel,
                    src_len: part.src_len,
                    node: Arc::clone(&part.node),
                }
            }
        };
        let sup_abs = inner_sup.as_ref().map(&wrap_part);
        let sub_abs = inner_sub.as_ref().map(&wrap_part);
        return (wrapped_b, sup_abs, sub_abs, prime_open);
    }

    (item, None, None, prime_open)
}

fn pack_scripts(
    base: SemanticItem,
    sup: Option<SemanticItem>,
    sub: Option<SemanticItem>,
    min_end: u32,
) -> SemanticItem {
    if sup.is_none() && sub.is_none() {
        return base;
    }
    let mut start = base.rel_src_start;
    let mut end = base.rel_src_start.saturating_add(base.src_len).max(min_end);
    if let Some(ref s) = sup {
        start = start.min(s.rel_src_start);
        end = end.max(s.rel_src_start.saturating_add(s.src_len));
    }
    if let Some(ref s) = sub {
        start = start.min(s.rel_src_start);
        end = end.max(s.rel_src_start.saturating_add(s.src_len));
    }
    let total_len = end.saturating_sub(start);
    let reb_base = rebind_child(base, start);
    let reb_sup = sup.map(|s| rebind_child(s, start));
    let reb_sub = sub.map(|s| rebind_child(s, start));
    SemanticItem {
        rel_src_start: start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Scripts {
                base: reb_base,
                sup: reb_sup,
                sub: reb_sub,
                is_prescript: false,
            },
        )),
    }
}

fn script_child_style(host: &Host<'_, '_>) -> ScopeStyle {
    let cur = host.active_style();
    ScopeStyle {
        in_text: false,
        math_level: match cur.math_level {
            crate::semantic::MathLevel::Disp | crate::semantic::MathLevel::Inline => {
                crate::semantic::MathLevel::Script
            }
            crate::semantic::MathLevel::Script | crate::semantic::MathLevel::SubScript => {
                crate::semantic::MathLevel::SubScript
            }
        },
        ..cur
    }
}

async fn parse_script_argument(
    host: &mut Host<'_, '_>,
    is_sup: bool,
    child_st: ScopeStyle,
) -> SemanticItem {
    if !super::expand_leading_macros_for_arg(host).await {
        return (host.registry().hooks.empty_placeholder)(host.last_rel_end());
    }
    host.skip_trivia();
    let Some(peek) = host.peek_atom(0) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_SCRIPT,
            "Missing superscript or subscript argument",
            RelSpan::new(off, 0),
            off,
        );
        return (host.registry().hooks.empty_placeholder)(off);
    };
    let peek_kind = peek.kind;
    let peek_span = peek.span;
    if matches!(
        peek_kind,
        LexAtomKind::SuperMark | LexAtomKind::SubMark | LexAtomKind::PrimeMark
    ) {
        let sp = host.eat_atom(RoleTag::ARG_0, SemTokClass::Operator);
        if is_sup {
            host.emit_strict_error(
                ErrorId::MISSING_OPEN_FOR_SUP,
                "Missing open brace for superscript",
                sp,
                sp.end(),
            );
        } else {
            host.emit_strict_error(
                ErrorId::MISSING_OPEN_FOR_SUB,
                "Missing open brace for subscript",
                sp,
                sp.end(),
            );
        }
        return (host.registry().hooks.empty_placeholder)(peek_span.rel_start);
    }
    host.parse_math_field(
        &SLOT_ARG_0,
        if is_sup { "superscript" } else { "subscript" },
        Some(child_st),
    )
    .await
}

// ============================================================================
// 1. Superscript `^` & Subscript `_`
// ============================================================================

async fn eval_superscript(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let prev = host
        .pop_preceding_atom()
        .unwrap_or_else(|| empty_base_at(host, site.span.rel_start));
    let (base, mut sup, sub, mut prime_sup_open) = unpack_scripted_base(prev);

    let marker = host.open_node(ID_SUPERSCRIPT, RoleTag::ROOT, LexMode::Math);
    let mark_sp = host.eat_atom(RoleTag::CMD, SemTokClass::Operator);

    if sup.is_some() {
        host.emit_strict_error(
            ErrorId::DOUBLE_EXPONENT,
            "Double exponent: use braces to clarify",
            mark_sp,
            mark_sp.end(),
        );
    }

    let child_st = script_child_style(host);
    let arg = parse_script_argument(host, true, child_st).await;

    if let Some(p_sup) = prime_sup_open.take() {
        let p_start = p_sup.rel_src_start;
        let p_end = p_start.saturating_add(p_sup.src_len);
        let a_end = arg.rel_src_start.saturating_add(arg.src_len);
        let tot_start = p_start.min(arg.rel_src_start);
        let tot_len = p_end.max(a_end).saturating_sub(tot_start);
        let comb = [rebind_child(p_sup, tot_start), rebind_child(arg, tot_start)];
        sup = Some(SemanticItem {
            rel_src_start: tot_start,
            src_len: tot_len,
            node: Arc::new(SemanticNode::new(
                tot_len,
                SemanticKind::Row {
                    items: Arc::from(comb),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            )),
        });
    } else if sup.is_none() {
        sup = Some(arg);
    }

    let out = pack_scripts(base, sup, sub, mark_sp.end());
    host.close_node(marker, Some(&out.node));
    host.push_item(out);
    None
}

async fn eval_subscript(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let prev = host
        .pop_preceding_atom()
        .unwrap_or_else(|| empty_base_at(host, site.span.rel_start));
    let (base, mut sup, mut sub, mut prime_sup_open) = unpack_scripted_base(prev);

    let marker = host.open_node(ID_SUBSCRIPT, RoleTag::ROOT, LexMode::Math);
    let mark_sp = host.eat_atom(RoleTag::CMD, SemTokClass::Operator);

    if let Some(p_sup) = prime_sup_open.take() {
        sup = Some(p_sup);
    }
    if sub.is_some() {
        host.emit_strict_error(
            ErrorId::DOUBLE_SUBSCRIPTS,
            "Double subscripts: use braces to clarify",
            mark_sp,
            mark_sp.end(),
        );
    }

    let child_st = script_child_style(host);
    let arg = parse_script_argument(host, false, child_st).await;
    if sub.is_none() {
        sub = Some(arg);
    }

    let out = pack_scripts(base, sup, sub, mark_sp.end());
    host.close_node(marker, Some(&out.node));
    host.push_item(out);
    None
}

// ============================================================================
// 2. Prime `'` (Run Coalescing `\u{2032}`..`\u{2057}` + `prime_sup_open` for `x'^2`)
// ============================================================================

fn eval_prime(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let prev = host
        .pop_preceding_atom()
        .unwrap_or_else(|| empty_base_at(host, site.span.rel_start));
    let (base, sup, sub, prime_sup_open) = unpack_scripted_base(prev);

    let marker = host.open_node(ID_PRIME, RoleTag::ROOT, LexMode::Math);
    let first_sp = host.eat_atom(RoleTag::CMD, SemTokClass::Operator);

    if sup.is_some() || prime_sup_open.is_some() {
        host.emit_strict_error(
            ErrorId::DOUBLE_EXPONENT_PRIME,
            "Prime causes double exponent: use braces to clarify",
            first_sp,
            first_sp.end(),
        );
        let restored = pack_scripts(base, sup.or(prime_sup_open), sub, first_sp.end());
        host.close_node(marker, Some(&restored.node));
        host.push_item(restored);
        return None;
    }

    let mut run_spans = vec![first_sp];
    loop {
        host.skip_trivia();
        if host
            .peek_atom(0)
            .is_some_and(|p| p.kind == LexAtomKind::PrimeMark || p.text == "\u{2019}")
        {
            run_spans.push(host.eat_atom(RoleTag::CMD, SemTokClass::Operator));
        } else {
            break;
        }
    }

    let p_start = run_spans[0].rel_start;
    let p_end = run_spans.last().unwrap().end();
    let plen = p_end.saturating_sub(p_start);

    let combined_ch = match run_spans.len() {
        1 => Some('\u{2032}'),
        2 => Some('\u{2033}'),
        3 => Some('\u{2034}'),
        4 => Some('\u{2057}'),
        _ => None,
    };

    let mut prime_items = Vec::with_capacity(run_spans.len());
    if let Some(pch) = combined_ch {
        prime_items.push(make_sym_item(
            host,
            pch,
            SemAtomClass::Ord,
            SymKind::Fixed,
            RelSpan::new(0, plen),
        ));
    } else {
        for sp in &run_spans {
            prime_items.push(make_sym_item(
                host,
                '\u{2032}',
                SemAtomClass::Ord,
                SymKind::Fixed,
                RelSpan::new(sp.rel_start.saturating_sub(p_start), sp.len),
            ));
        }
    }

    let prime_sup_item = SemanticItem {
        rel_src_start: p_start,
        src_len: plen,
        node: Arc::new(SemanticNode::new(
            plen,
            SemanticKind::Row {
                items: prime_items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    };

    let base_or_sub = pack_scripts(base, None, sub, p_start);
    host.close_node(marker, Some(&prime_sup_item.node));
    host.push_atom_entry(AtomEntry {
        item: base_or_sub,
        prime_sup_open: Some(prime_sup_item),
    });
    None
}

// ============================================================================
// 3. `\limits`, `\nolimits`, `\displaylimits`
// ============================================================================

fn is_limits_capable_operator(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::OpAtom { .. } => true,
        SemanticKind::Sym { class, .. }
        | SemanticKind::ClassOverride { class, .. }
        | SemanticKind::Stack { class, .. }
        | SemanticKind::CenterOver { class, .. } => *class == SemAtomClass::Op,
        SemanticKind::HorizBrace { limits: true, .. } | SemanticKind::SideSet { .. } => true,
        SemanticKind::Scripts {
            base,
            is_prescript: false,
            ..
        } => is_limits_capable_operator(&base.node),
        SemanticKind::Row {
            items,
            is_brace_scope: false,
            ..
        } if items.len() == 1 => is_limits_capable_operator(&items[0].node),
        SemanticKind::Boxed {
            body,
            border_thickness,
            padding,
            width_override: None,
            ..
        } if border_thickness.value == 0 && padding.value == 0 => {
            is_limits_capable_operator(&body.node)
        }
        _ => false,
    }
}

fn apply_limits_override(base: SemanticItem, new_lim: SemLimits, end_rel: u32) -> SemanticItem {
    let span_len = end_rel.saturating_sub(base.rel_src_start).max(base.src_len);
    let updated_kind = match &base.node.kind {
        SemanticKind::OpAtom {
            large_ch,
            small_ch,
            label,
            body,
            ..
        } => SemanticKind::OpAtom {
            large_ch: *large_ch,
            small_ch: *small_ch,
            label: label.clone(),
            body: body.clone(),
            limits: new_lim,
        },
        SemanticKind::Scripts {
            base: inner_b,
            sup,
            sub,
            is_prescript: false,
        } => {
            let inner_end = inner_b.rel_src_start.saturating_add(inner_b.src_len);
            let updated_b = apply_limits_override(inner_b.clone(), new_lim, inner_end);
            SemanticKind::Scripts {
                base: updated_b,
                sup: sup.clone(),
                sub: sub.clone(),
                is_prescript: false,
            }
        }
        SemanticKind::Row {
            items,
            is_brace_scope: false,
            edit_zone,
        } if items.len() == 1 => {
            let inner_end = span_len.max(items[0].rel_src_start.saturating_add(items[0].src_len));
            let updated_inner = apply_limits_override(items[0].clone(), new_lim, inner_end);
            SemanticKind::Row {
                items: Arc::from([updated_inner]),
                is_brace_scope: false,
                edit_zone: *edit_zone,
            }
        }
        SemanticKind::Boxed {
            body,
            ink,
            surface,
            border_ink,
            border_thickness,
            border_dashed,
            border_sides,
            padding,
            width_override: None,
            placement,
            class,
        } if border_thickness.value == 0 && padding.value == 0 => {
            let inner_end = span_len.max(body.rel_src_start.saturating_add(body.src_len));
            let updated_body = apply_limits_override(body.clone(), new_lim, inner_end);
            SemanticKind::Boxed {
                body: updated_body,
                ink: *ink,
                surface: *surface,
                border_ink: *border_ink,
                border_thickness: *border_thickness,
                border_dashed: *border_dashed,
                border_sides: *border_sides,
                padding: *padding,
                width_override: None,
                placement: *placement,
                class: *class,
            }
        }
        SemanticKind::HorizBrace {
            ch,
            over,
            is_square_bracket,
            rule_thickness,
            arm_len,
            body,
            ..
        } => SemanticKind::HorizBrace {
            ch: *ch,
            over: *over,
            is_square_bracket: *is_square_bracket,
            limits: new_lim != SemLimits::Side,
            rule_thickness: *rule_thickness,
            arm_len: *arm_len,
            body: body.clone(),
        },
        _ => {
            let inner_item = SemanticItem {
                rel_src_start: 0,
                src_len: base.src_len,
                node: Arc::clone(&base.node),
            };
            SemanticKind::OpAtom {
                large_ch: None,
                small_ch: None,
                label: None,
                body: Some(inner_item),
                limits: new_lim,
            }
        }
    };
    SemanticItem {
        rel_src_start: base.rel_src_start,
        src_len: span_len,
        node: Arc::new(SemanticNode::new(span_len, updated_kind)),
    }
}

fn eval_limits_modifier(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_LIMITS);
    let cs_display = site.display_name(spec, host);
    let new_lim = match site.elem_id {
        ID_LIMITS => SemLimits::AboveBelow,
        ID_NOLIMITS => SemLimits::Side,
        _ => SemLimits::AutoDisp,
    };

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let kw_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some(mut prev) = host.pop_preceding_atom() else {
        host.emit_strict_error(
            ErrorId::MISPLACED_LIMITS,
            format!("{cs_display} is allowed only on operators"),
            kw_sp,
            kw_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    };

    if !is_limits_capable_operator(&prev.item.node) {
        host.emit_strict_error(
            ErrorId::MISPLACED_LIMITS,
            format!("{cs_display} is allowed only on operators"),
            kw_sp,
            kw_sp.end(),
        );
        host.close_node(marker, Some(&prev.item.node));
        host.push_atom_entry(prev);
        return None;
    }

    let target_end = if prev.prime_sup_open.is_some()
        || matches!(&prev.item.node.kind, SemanticKind::Scripts { .. })
    {
        prev.item
            .rel_src_start
            .saturating_add(prev.item.src_len)
            .max(kw_sp.end())
    } else {
        kw_sp.end()
    };
    prev.item = apply_limits_override(prev.item, new_lim, target_end);
    host.close_node(marker, Some(&prev.item.node));
    host.push_atom_entry(prev);
    None
}

// ============================================================================
// Static `ElementSpec` Descriptors
// ============================================================================

pub(crate) static ELEM_SUPERSCRIPT: ElementSpec = ElementSpec {
    id: ID_SUPERSCRIPT,
    debug_name: "^",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('^')],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_superscript),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_SUBSCRIPT: ElementSpec = ElementSpec {
    id: ID_SUBSCRIPT,
    debug_name: "_",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('_')],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_subscript),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_PRIME: ElementSpec = ElementSpec {
    id: ID_PRIME,
    debug_name: "'",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('\''), TriggerPattern::Char('\u{2019}')],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_prime),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_LIMITS: ElementSpec = ElementSpec {
    id: ID_LIMITS,
    debug_name: "limits",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("limits")],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_limits_modifier),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_NOLIMITS: ElementSpec = ElementSpec {
    id: ID_NOLIMITS,
    debug_name: "nolimits",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("nolimits")],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_limits_modifier),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_DISPLAYLIMITS: ElementSpec = ElementSpec {
    id: ID_DISPLAYLIMITS,
    debug_name: "displaylimits",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("displaylimits")],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_limits_modifier),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};
