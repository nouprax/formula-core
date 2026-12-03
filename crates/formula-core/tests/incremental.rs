//! Comprehensive Verification Suite for Composition IR & Sub-Millisecond
//! Incremental Editing Pipeline:
//! 1. TeX / MathJax / `amsmath` dialect, multi-font `FontSlot`, and `PaintToken` conformance.
//! 2. 500-step multi-seed differential equivalence fuzzing (`Session::edit` vs `compile_math`).
//! 3. Spatial & source queries (`hit_test`, `caret_rect`, `selection_rects`).
//! 4. All 4 Hard Sublinear Complexity Gates (`StepStats` & `Arc::ptr_eq`).
//! 5. Automated Zero-`g/j/y` public identifier audit.
//! 6. Deep nesting (`700` levels on a `2 MiB` stack) & deterministic `StepStats` reuse verification.

use std::sync::Arc;

use formula_core::{
    CaretSide, Edit, FlatOp, FontSlot, FrameRole, MathMode, ONE_EM, PaintToken, Session,
    SessionOpts, ThemeSlot, compile_math,
};

#[test]
fn multi_font_slots_and_paint_tokens_preserve_dialect_semantics() {
    // 1. Multi-font slot addressing (`MathItalic`, `MainBold`, `CalRegular`, `AmsRegular`,
    //    `FrakRegular`, `SansRegular`, `MonoRegular`, `ScriptRegular`, `TextFallback`).
    let snap = compile_math(
        r"x + \mathbf{B} + \mathcal{C} + \mathbb{R} + \mathfrak{F} + \mathsf{S} + \mathtt{T} + \mathscr{L} + \text{中文 $k^2$}",
        MathMode::Disp,
    );
    assert!(snap.issues().is_empty(), "issues: {:?}", snap.issues());
    let tape = snap.emit_tape();
    let slots: Vec<FontSlot> = tape
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| c.slot)
        .collect();

    assert!(slots.contains(&FontSlot::MathItalic), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::MainBold), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::CalRegular), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::AmsRegular), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::FrakRegular), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::SansRegular), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::MonoRegular), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::ScriptRegular), "slots: {slots:?}");
    assert!(slots.contains(&FontSlot::TextFallback), "slots: {slots:?}");

    // 2. Design-token `PaintToken` scoping (`{\color{red} x + \textcolor{blue}{z}} + w`),
    //    `\colorbox`, `\fcolorbox`, `\boxed`, and explicit `#1A2B3C` hex!
    let color_snap = compile_math(
        r"{\color{red} x + \textcolor{blue}{z}} + w + \colorbox{yellow}{m} + \fcolorbox{green}{cyan}{n} + \textcolor{#1A2B3C}{q}",
        MathMode::Disp,
    );
    assert!(color_snap.issues().is_empty(), "{:?}", color_snap.issues());
    let cmds = color_snap.emit_tape();
    let find_char = |ch: char| {
        cmds.as_slice()
            .iter()
            .find(|c| c.op == FlatOp::DrawChar && c.codepoint == u32::from(ch))
            .unwrap_or_else(|| panic!("missing char '{ch}' in tape"))
    };

    assert_eq!(
        find_char('x').ink,
        PaintToken::Semantic(ThemeSlot::TokenRed)
    );
    assert_eq!(
        find_char('z').ink,
        PaintToken::Semantic(ThemeSlot::TokenBlue)
    );
    assert_eq!(find_char('w').ink, PaintToken::Inherit);
    assert_eq!(
        find_char('q').ink,
        PaintToken::FixedSrgb(0x1A, 0x2B, 0x3C, 0xFF)
    );
    assert!(
        cmds.as_slice()
            .iter()
            .any(|c| c.op == FlatOp::FillRect
                && c.ink == PaintToken::Semantic(ThemeSlot::TokenYellow)),
        "expected TokenYellow FillRect for \\colorbox"
    );
    assert!(
        cmds.as_slice()
            .iter()
            .any(|c| c.op == FlatOp::StrokeRect
                && c.ink == PaintToken::Semantic(ThemeSlot::TokenGreen)),
        "expected TokenGreen StrokeRect for \\fcolorbox"
    );
}

#[test]
fn fractions_radicals_limits_delimiters_seam_flips_and_amsmath_grids() {
    // 1. Seam `Bin <-> Ord` spacing rule: `-x` (tight unary Ord) vs `a - x` (binary `4 mu` gaps)!
    let unary = compile_math("-x", MathMode::Inline);
    let binary = compile_math("a - x", MathMode::Inline);
    let a_only = compile_math("a", MathMode::Inline);
    // `width("a - x") - width("a") - width("-x")` MUST be positive (`8 mu` = `4/9 em` > 0)!
    let extra_bin_space = binary.bounds().width - a_only.bounds().width - unary.bounds().width;
    assert!(
        extra_bin_space > ONE_EM / 4,
        "expected binary spacing (~0.44em) in `a - x`, got {extra_bin_space}"
    );

    // 2. `\limits` vs `\nolimits` on `\sum` and `\int`!
    let sum_disp = compile_math(r"\sum_{i=1}^{n} x_i", MathMode::Disp);
    let sum_inline = compile_math(r"\sum_{i=1}^{n} x_i", MathMode::Inline);
    let int_limits = compile_math(r"\int\limits_{0}^{\infty} f(x)\,dx", MathMode::Inline);
    assert!(
        sum_disp.bounds().ascent > sum_inline.bounds().ascent,
        "display \\sum limits should stack higher than inline side scripts"
    );
    assert!(
        int_limits.bounds().ascent > sum_inline.bounds().ascent,
        "\\int\\limits should place upper limit above integral"
    );

    // 3. Extensible multi-piece delimiter assembly (`Size4Regular`) on tall matrices!
    let tall_delim = compile_math(
        r"\left( \begin{matrix} 1 \\ 2 \\ 3 \\ 4 \\ 5 \\ 6 \end{matrix} \right)",
        MathMode::Disp,
    );
    let tall_tape = tall_delim.emit_tape();
    assert!(
        tall_tape
            .as_slice()
            .iter()
            .any(|c| c.slot == FontSlot::Size4Regular),
        "expected extensible Size4Regular pieces on 6-row matrix"
    );

    // 4. Comprehensive dialect sweep: infix `\over`/`\choose`, `\sqrt[3]`, `\cancel`, `cases`, `array`, `align`, `gather`.
    let dialect_cases = [
        r"{a + 1 \over b + 2} + {n \choose k} + \cfrac{1}{1 + \cfrac{1}{x}}",
        r"\sqrt{x^2 + 1} + \sqrt[3]{27} + \root 4 \of {16}",
        r"\hat{x} + \widehat{xyz} + \overline{a+b} + \underbrace{1+2+3}_{=6} + \xrightarrow[\text{sub}]{\text{sup}}",
        r"\cancel{x} + \bcancel{z} + \xcancel{w} + \boxed{E = mc^2}",
        r"\begin{cases} x^2 & x \ge 0 \\ -x & x < 0 \end{cases}",
        r"\begin{array}{|l|c:r|} \hline a & b & c \\ \hline 1 & 2 & 3 \\ \hline \end{array}",
        r"\begin{align} f(x) &= x^2 + 2x + 1 \\ &= (x + 1)^2 \end{align}",
        r"\begin{gather} a + b = c \\ d + e = f \end{gather}",
    ];
    for src in dialect_cases {
        let s = compile_math(src, MathMode::Disp);
        assert!(
            s.issues().is_empty(),
            "unexpected issue in `{src}`: {:?}",
            s.issues()
        );
        assert!(
            s.bounds().width > 0 && s.bounds().ascent > 0,
            "degenerate bounds for `{src}`"
        );
        assert!(s.emit_tape().count() > 0);
    }

    // 5. Sweep `testdata/layout/formulas.tsv` corpus to verify deterministic crash-free layout!
    let tsv = include_str!("../testdata/layout/formulas.tsv");
    let mut checked = 0usize;
    for line in tsv.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let formula = trimmed.split('\t').nth(2).unwrap_or(trimmed);
        let snap = compile_math(formula, MathMode::Disp);
        let _ = snap.emit_tape();
        checked += 1;
    }
    assert!(
        checked >= 150,
        "expected >= 150 corpus formulas, checked {checked}"
    );
}

#[test]
fn spatial_queries_hit_test_caret_and_selection_round_trip() {
    // 1. `\frac{a+b}{c+d}`: numerator vs denominator hit-testing & roles.
    let frac_src = r"\frac{a+b}{c+d}";
    let frac_snap = compile_math(frac_src, MathMode::Disp);
    let frac_tape = frac_snap.emit_tape();
    for cmd in frac_tape.as_slice() {
        if cmd.op == FlatOp::DrawChar {
            let center_u = cmd.u + cmd.width / 2;
            let center_v = cmd.v + (cmd.ascent - cmd.descent) / 2;
            let hit = frac_snap.hit_test(center_u, center_v);
            assert_eq!(
                hit.src_start, cmd.src_start,
                "CharAtom center round-trip failed"
            );
            assert_eq!(hit.src_len, cmd.src_end - cmd.src_start);
            assert_eq!(hit.role, FrameRole::Fraction);
        }
    }

    // 2. `x_{12}^{34}`: script-scaled carets & monotonic horizontal progression.
    let scr_src = "x_{12}^{34}";
    let scr_snap = compile_math(scr_src, MathMode::Disp);
    let c_base = scr_snap.caret_rect(0, CaretSide::Downstream);
    let c_sub1 = scr_snap.caret_rect(3, CaretSide::Downstream);
    let c_sub2 = scr_snap.caret_rect(4, CaretSide::Downstream);
    let c_sup3 = scr_snap.caret_rect(8, CaretSide::Downstream);
    let c_sup4 = scr_snap.caret_rect(9, CaretSide::Downstream);

    assert_eq!(c_base.scale, ONE_EM);
    assert!(c_sub1.scale < ONE_EM && c_sup3.scale < ONE_EM);
    assert!(c_sub1.v_base < 0, "subscript baseline should be < 0");
    assert!(c_sup3.v_base > 0, "superscript baseline should be > 0");
    assert!(
        c_sub2.u > c_sub1.u,
        "subscript caret u must increase monotonically"
    );
    assert!(
        c_sup4.u > c_sup3.u,
        "superscript caret u must increase monotonically"
    );

    // 3. `\frac{}{x}`: empty `{}` placeholder has zero draw commands AND valid interactive CaretStop!
    let empty_num = compile_math(r"\frac{}{x}", MathMode::Disp);
    let en_tape = empty_num.emit_tape();
    // Only fraction bar `FillRect` + `'x'` `DrawChar`!
    assert_eq!(en_tape.count(), 2);
    let ph_caret = empty_num.caret_rect(6, CaretSide::Downstream);
    assert!(
        ph_caret.v_base > 0,
        "empty numerator caret must sit above baseline"
    );
    let ph_hit = empty_num.hit_test(ph_caret.u, ph_caret.v_base + ph_caret.ascent / 2);
    assert_eq!(ph_hit.utf8_offset, 6);

    // 4. `\begin{pmatrix} a & b \\ c & d \end{pmatrix}`: cell hit-test & selection rectangles.
    let mat_src = r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}";
    let body_start = r"\begin{pmatrix}".len();
    let mat_snap = compile_math(mat_src, MathMode::Disp);
    let mat_tape = mat_snap.emit_tape();
    for target_ch in ['a', 'b', 'c', 'd'] {
        let cmd = mat_tape
            .as_slice()
            .iter()
            .find(|c| c.op == FlatOp::DrawChar && c.codepoint == u32::from(target_ch))
            .unwrap();
        let hit = mat_snap.hit_test(cmd.u + cmd.width / 2, cmd.v + cmd.ascent / 2);
        assert_eq!(hit.role, FrameRole::TableCell);
        let expected_idx = (body_start + mat_src[body_start..].find(target_ch).unwrap()) as u32;
        assert_eq!(hit.src_start, expected_idx);

        let rects = mat_snap.selection_rects((expected_idx as usize)..(expected_idx as usize + 1));
        assert_eq!(rects.len(), 1);
        assert!(rects[0].width > 0 && rects[0].extent_v > 0);
    }
}

#[test]
fn complexity_gates_sublinear_isolation_and_prefix_immunity() {
    // ========================================================================
    // GATE 1: 100-Term Additive Isolation (`frame_hits >= 99`, `Arc::ptr_eq`)
    // ========================================================================
    let terms: Vec<String> = (1..=100).map(|i| format!("x_{{{i}}}")).collect();
    let sum100 = terms.join(" + ");
    let mut sess = Session::with_text(&sum100, SessionOpts::default());

    // Capture `Arc<CstNode>` pointers of first and last `{...}` subscript scopes before edit!
    let first_brace_before = Arc::clone(sess.cst_root().children[2].as_node().unwrap());
    let last_brace_before = Arc::clone(sess.cst_root().children.last().unwrap().as_node().unwrap());

    let target = "x_{50}";
    let pos50 = sum100.find(target).unwrap();
    sess.edit(Edit {
        delete: (pos50 + 3)..(pos50 + 5),
        insert: "505",
    });
    let st1 = sess.last_stats();
    assert!(
        st1.frame_hits >= 99,
        "Gate 1 failed: expected frame_hits >= 99, got {st1:?}"
    );
    assert!(Arc::ptr_eq(
        sess.cst_root().children[2].as_node().unwrap(),
        &first_brace_before
    ));
    assert!(Arc::ptr_eq(
        sess.cst_root().children.last().unwrap().as_node().unwrap(),
        &last_brace_before
    ));
    assert_eq!(
        sess.snapshot().emit_tape(),
        compile_math(sess.source(), MathMode::Disp).emit_tape()
    );

    // ========================================================================
    // GATE 3: Prefix Shift Immunity (prepend `"a + "` at byte `0` -> `frame_misses <= 2`)
    // ========================================================================
    sess.edit(Edit {
        delete: 0..0,
        insert: "a + ",
    });
    let st3 = sess.last_stats();
    assert!(
        st3.frame_misses <= 2,
        "Gate 3 failed: expected frame_misses <= 2 on prefix shift, got {st3:?}"
    );
    assert!(st3.frame_hits >= 100);
    assert_eq!(
        sess.snapshot().emit_tape(),
        compile_math(sess.source(), MathMode::Disp).emit_tape()
    );

    // ========================================================================
    // GATE 2: 20×3 Alignment Cell Isolation (`cells_computed == 1`, `cells_reused == 59`)
    // ========================================================================
    let mut rows = Vec::with_capacity(20);
    for r in 0..20 {
        rows.push(format!("a_{{{r}}} & = b_{{{r}}} & + c_{{{r}}}"));
    }
    let align_src = format!("\\begin{{align}}\n{}\n\\end{{align}}", rows.join(" \\\\\n"));
    let mut grid_sess = Session::with_text(&align_src, SessionOpts::default());
    assert_eq!(grid_sess.last_stats().cells_computed, 60);

    let cell_10_1 = "= b_{10}";
    let cpos = align_src.find(cell_10_1).unwrap();
    grid_sess.edit(Edit {
        delete: cpos..(cpos + cell_10_1.len()),
        insert: "= b_{10} + 99",
    });
    let st2 = grid_sess.last_stats();
    assert_eq!(
        st2.cells_computed, 1,
        "Gate 2 failed: expected cells_computed == 1, got {st2:?}"
    );
    assert_eq!(
        st2.cells_reused, 59,
        "Gate 2 failed: expected cells_reused == 59, got {st2:?}"
    );
    assert_eq!(
        grid_sess.snapshot().emit_tape(),
        compile_math(grid_sess.source(), MathMode::Disp).emit_tape()
    );

    // ========================================================================
    // GATE 4: Macro & Color Scope Precision
    // ========================================================================
    let mc_src = r"\newcommand{\pair}{p_1 + p_2} {\pair} + {q_1 + q_2 + q_3} + \textcolor{red}{u_1^2 + u_2^2}";
    let mut mc_sess = Session::with_text(mc_src, SessionOpts::default());

    // 4a. Edit `\pair` macro body: `{q_1 + q_2 + q_3}` and `{u_1^2 + u_2^2}` MUST hit Stage-2 & Stage-3 caches!
    let p2_pos = mc_src.find("p_2").unwrap();
    mc_sess.edit(Edit {
        delete: p2_pos..(p2_pos + 3),
        insert: "p_9",
    });
    let st4a = mc_sess.last_stats();
    assert!(
        st4a.ir_reused >= 6,
        "untouched scopes should reuse Semantic IR: {st4a:?}"
    );
    assert!(
        st4a.frame_hits >= 2,
        "untouched scopes should hit Frame cache: {st4a:?}"
    );
    assert_eq!(
        mc_sess.snapshot().emit_tape(),
        compile_math(mc_sess.source(), MathMode::Disp).emit_tape()
    );

    // 4b. Change `red` -> `blue` in `\textcolor{red}{u_1^2 + u_2^2}`:
    //     Inner `{u_1^2 + u_2^2}` MUST NOT rebuild Semantic IR (`ir_reused` covers it, and `ir_rebuilt` only updates outer Boxed + Root)!
    let cur_mc = mc_sess.source().to_owned();
    let red_pos = cur_mc.find("red").unwrap();
    mc_sess.edit(Edit {
        delete: red_pos..(red_pos + 3),
        insert: "blue",
    });
    let st4b = mc_sess.last_stats();
    assert!(
        st4b.ir_reused >= 10,
        "expected inner math IR reuse on color change: {st4b:?}"
    );
    assert_eq!(
        mc_sess.snapshot().emit_tape(),
        compile_math(mc_sess.source(), MathMode::Disp).emit_tape()
    );
}

#[test]
fn randomized_500_step_live_editing_matches_full_compile_bit_for_bit() {
    let snippets = [
        "x",
        "2",
        " + ",
        " - ",
        "{",
        "}",
        "^2",
        "_k",
        r"\frac{1}{x}",
        r"\sqrt{a+b}",
        r"\textcolor{red}{z}",
        r"\color{blue}",
        r"\left( x \right)",
        r"\newcommand{\foo}{m+n}",
        r"\foo ",
        r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
        "&",
        r"\\",
        r"\fra",
        r"\sum_{i=1}^n ",
        "α",
        "中文",
    ];

    for seed in 1u64..=8 {
        let mut rng = seed.wrapping_mul(0xD1B5_4A32_D192_ED03);
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };

        let init = r"\newcommand{\k}{a_0} \frac{\k + x_1}{1 - z} + \begin{pmatrix} p & q \\ r & s \end{pmatrix}";
        let mut sess = Session::with_text(init, SessionOpts::default());
        let mut history: Vec<String> = vec![init.to_owned()];

        for step in 0..500 {
            let cur = sess.source().to_owned();
            // Every 25th step, test undo/revert to an earlier state via incremental diff!
            if step % 25 == 24 && history.len() > 2 {
                let prev_target = &history[history.len() - 3];
                sess.set_source(prev_target);
            } else {
                let bounds: Vec<usize> = cur
                    .char_indices()
                    .map(|(i, _)| i)
                    .chain(std::iter::once(cur.len()))
                    .collect();
                let i1 = (next_u64() as usize) % bounds.len();
                let span = ((next_u64() as usize) % 6).min(bounds.len() - 1 - i1);
                let del = bounds[i1]..bounds[i1 + span];
                let ins = if cur.len() > 360 || (next_u64() % 3 == 0) {
                    ""
                } else {
                    snippets[(next_u64() as usize) % snippets.len()]
                };
                sess.edit(Edit {
                    delete: del,
                    insert: ins,
                });
            }

            let inc_snap = sess.snapshot();
            let full_snap = compile_math(sess.source(), MathMode::Disp);

            assert_eq!(
                inc_snap.bounds(),
                full_snap.bounds(),
                "Bounds drift at seed={seed} step={step}\nsrc={:?}",
                sess.source()
            );
            assert_eq!(
                inc_snap.emit_tape(),
                full_snap.emit_tape(),
                "RenderTape drift at seed={seed} step={step}\nsrc={:?}",
                sess.source()
            );

            if history.len() < 64 {
                history.push(sess.source().to_owned());
            }
        }
    }
}

#[test]
fn zero_g_j_y_public_identifier_audit() {
    // Verbatim enum variant names given in specification §1.2–1.4 code blocks:
    let spec_verbatim_allowlist = [
        "MainRegular",
        "Size1Regular",
        "Size2Regular",
        "Size3Regular",
        "Size4Regular",
        "AmsRegular",
        "CalRegular",
        "FrakRegular",
        "SansRegular",
        "MonoRegular",
        "ScriptRegular",
        "InkPrimary",
        "TokenGreen",
        "TokenOrange",
        "TokenCyan",
        "TokenYellow",
        "FixedSrgb",
        "GroupScope",
    ];

    let ffi_inc = include_str!("../../formula-core-ffi/src/lib.rs")
        .split("// Incremental Session")
        .nth(1)
        .expect("FFI Incremental Session section present");
    let uniffi_inc = include_str!("../../formula-core-uniffi/src/lib.rs")
        .split("// Incremental Session")
        .nth(1)
        .expect("UniFFI Incremental Session section present");
    let wasm_inc = include_str!("../../formula-core-wasm/src/lib.rs")
        .split("// Incremental Session")
        .nth(1)
        .expect("WASM Incremental Session section present");

    let files_to_audit: &[(&str, &str)] = &[
        ("ir.rs", include_str!("../src/ir.rs")),
        ("tape.rs", include_str!("../src/tape.rs")),
        ("cst.rs", include_str!("../src/cst.rs")),
        ("semantic/mod.rs", include_str!("../src/semantic/mod.rs")),
        ("compose/mod.rs", include_str!("../src/compose/mod.rs")),
        ("session.rs", include_str!("../src/session.rs")),
        ("formula-core-ffi (session)", ffi_inc),
        ("formula-core-uniffi (session)", uniffi_inc),
        ("formula-core-wasm (session)", wasm_inc),
    ];

    for &(fname, content) in files_to_audit {
        let prod_part = content.split("#[cfg(test)]").next().unwrap_or(content);
        let mut in_pub_enum = false;
        let mut brace_depth = 0i32;

        for (line_no, raw_line) in prod_part.lines().enumerate() {
            let code = raw_line.split("//").next().unwrap_or("").trim();
            if code.is_empty() || code.starts_with('#') {
                continue;
            }

            if let Some(ident) = extract_pub_decl_ident(code) {
                assert_no_gjy(fname, line_no + 1, ident, &spec_verbatim_allowlist);
            }
            if code.starts_with("pub enum ") {
                in_pub_enum = true;
                brace_depth = 0;
            }
            if in_pub_enum {
                brace_depth += code.chars().filter(|&c| c == '{').count() as i32;
                brace_depth -= code.chars().filter(|&c| c == '}').count() as i32;
                if brace_depth == 1
                    && !code.starts_with("pub enum ")
                    && let Some(var_ident) = code
                        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                        .find(|s| !s.is_empty())
                {
                    assert_no_gjy(fname, line_no + 1, var_ident, &spec_verbatim_allowlist);
                }
                if brace_depth <= 0 && code.contains('}') {
                    in_pub_enum = false;
                }
            }
        }
    }
}

fn extract_pub_decl_ident(code: &str) -> Option<&str> {
    if !code.starts_with("pub ") || code.starts_with("pub(crate)") || code.starts_with("pub(super)")
    {
        return None;
    }
    let rest = code.strip_prefix("pub ")?.trim_start();
    let rest = rest.strip_prefix("const ").unwrap_or(rest).trim_start();
    for kw in ["struct ", "enum ", "type ", "fn ", "trait "] {
        if let Some(after) = rest.strip_prefix(kw) {
            return after
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .find(|s| !s.is_empty());
        }
    }
    // `pub field_name: Type`
    if rest.contains(':') && !rest.starts_with("use ") && !rest.starts_with("mod ") {
        return rest
            .split(':')
            .next()?
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .find(|s| !s.is_empty());
    }
    None
}

fn assert_no_gjy(file: &str, line: usize, ident: &str, allowlist: &[&str]) {
    if allowlist.contains(&ident) {
        return;
    }
    let bad = ident
        .chars()
        .any(|c| matches!(c, 'g' | 'j' | 'y' | 'G' | 'J' | 'Y'));
    assert!(
        !bad,
        "Zero-g/j/y violation in {file}:{line} on public identifier `{ident}`"
    );
}

#[test]
fn incremental_100_fraction_steady_state_reuse_and_equivalence() {
    let terms: Vec<String> = (1..=100)
        .map(|i| format!(r"\frac{{x_{{{i}}} + 1}}{{z_{{{i}}}}}"))
        .collect();
    let formula = terms.join(" + ");
    let mut sess = Session::with_text(&formula, SessionOpts::default());

    for step in 0..100 {
        let target_idx = (step % 90) + 5;
        let pat = format!("x_{{{target_idx}}}");
        if let Some(pos) = sess.source().find(&pat) {
            let edit_at = pos + pat.len();
            sess.edit(Edit {
                delete: edit_at..edit_at,
                insert: "^2",
            });
            let st = sess.last_stats();
            assert!(
                st.frame_hits >= 99 && st.frame_misses <= 5,
                "expected sublinear frame reuse on 100-fraction edit, got {st:?}"
            );
            let full = compile_math(sess.source(), MathMode::Disp);
            assert_eq!(sess.snapshot().emit_tape(), full.emit_tape());

            // Revert `^2` so formula length stays steady across all 100 edits.
            sess.edit(Edit {
                delete: edit_at..(edit_at + 2),
                insert: "",
            });
            assert!(sess.last_stats().frame_hits >= 99);
        }
    }
}

#[test]
fn fault_guards_seam_bin_ord_and_negative_macro_probes() {
    // 1. Seam `Bin <-> Ord` flip guard (Fault Injection #2):
    // Initially `-x` has leading `-` coerced `Bin -> Ord` (zero space before `x`).
    // Prepending `"a "` flips `-` back to binary `Bin` (`medmuskip` on both sides).
    let mut seam_sess = Session::with_text("-x", SessionOpts::default());
    assert_eq!(
        seam_sess.snapshot().emit_tape(),
        compile_math("-x", MathMode::Disp).emit_tape()
    );
    seam_sess.edit(Edit {
        delete: 0..0,
        insert: "a ",
    });
    assert_eq!(
        seam_sess.snapshot().emit_tape(),
        compile_math("a -x", MathMode::Disp).emit_tape(),
        "Seam Bin<->Ord flip mismatch when prepending `a ` before `-x`"
    );

    // Deleting `"a "` flips `-` back to unary `Ord`!
    seam_sess.edit(Edit {
        delete: 0..2,
        insert: "",
    });
    assert_eq!(
        seam_sess.snapshot().emit_tape(),
        compile_math("-x", MathMode::Disp).emit_tape(),
        "Seam Bin<->Ord flip mismatch when deleting `a ` before `-x`"
    );

    // 2. Negative `MacroReadSet` probe guard (Fault Injection #3):
    // Initially `\foo` is undefined inside `{ \foo + 1 }`, recording a negative `None` probe.
    // Prepending `\newcommand{\foo}{42} ` MUST invalidate `{ \foo + 1 }` while reusing `{ p + q }`!
    let mut neg_sess = Session::with_text(r"{ \foo + 1 } + { p + q }", SessionOpts::default());
    assert!(
        !neg_sess.snapshot().issues().is_empty(),
        "Undefined `\\foo` should report a recoverable ParseIssue initially"
    );
    neg_sess.edit(Edit {
        delete: 0..0,
        insert: r"\newcommand{\foo}{42} ",
    });
    let expected = compile_math(
        r"\newcommand{\foo}{42} { \foo + 1 } + { p + q }",
        MathMode::Disp,
    );
    assert_eq!(
        neg_sess.snapshot().emit_tape(),
        expected.emit_tape(),
        "Negative macro probe invalidation failed when defining previously-undefined `\\foo`"
    );
    assert!(
        neg_sess.snapshot().issues().is_empty(),
        "Defining `\\foo` must clear the recoverable ParseIssue"
    );
    assert!(
        neg_sess.last_stats().ir_reused >= 3,
        "Untouched sibling `{{ p + q }}` must be reused via MacroReadSet firewall: {:?}",
        neg_sess.last_stats()
    );
}

#[test]
fn review_regressions_script_text_font_decls_starred_op_and_user_env() {
    // 1. `\text{...}` inside subscripts/superscripts scales with active `MathLevel`!
    let sub_text = compile_math(r"x_{\text{foo}}", MathMode::Disp);
    let sub_cmds = sub_text.emit_tape();
    let f_cmd = sub_cmds
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('f'))
        .expect("found 'f' in \\text{foo}");
    assert!(
        f_cmd.scale < ONE_EM,
        "expected subscript \\text{{foo}} scale < ONE_EM, got {}",
        f_cmd.scale
    );

    // 2. Legacy font declarations (`{\rm ab} c`, `{\bf xy}`) apply to the remainder of the group!
    let rm_decl = compile_math(r"{\rm ab} c", MathMode::Disp);
    let rm_cmds = rm_decl.emit_tape();
    assert_eq!(rm_cmds.count(), 3);
    assert_eq!(rm_cmds.as_slice()[0].slot, FontSlot::MainRegular);
    assert_eq!(rm_cmds.as_slice()[1].slot, FontSlot::MainRegular);
    assert_eq!(rm_cmds.as_slice()[2].slot, FontSlot::MathItalic);

    // 3. `\DeclareMathOperator*{\foo}{foo}\foo_{x}` emits `\operatorname` + `*` and stacks limits in Disp!
    let star_op = compile_math(r"\DeclareMathOperator*{\foo}{foo}\foo_{x}", MathMode::Disp);
    assert!(
        star_op.issues().is_empty(),
        "unexpected issue on starred DeclareMathOperator*: {:?}",
        star_op.issues()
    );
    let plain_op = compile_math(r"\DeclareMathOperator{\foo}{foo}\foo_{x}", MathMode::Disp);
    assert!(
        star_op.bounds().descent > plain_op.bounds().descent,
        "starred operator should place `_x` below `foo` in display mode"
    );

    // 4. Parameterized `\newenvironment{foo}[n][default]{open}{close}` substitutes `#1..#n`!
    let user_env = compile_math(
        r"\newenvironment{foo}[1]{#1}{}\begin{foo}{x}z\end{foo}",
        MathMode::Disp,
    );
    assert!(
        user_env.issues().is_empty(),
        "unexpected issue on parameterized \\newenvironment: {:?}",
        user_env.issues()
    );
    assert_eq!(
        user_env.emit_tape().count(),
        2,
        "expected `xz` (2 chars), not literal `#1xz`"
    );

    let user_env_opt = compile_math(
        r"\newenvironment{wrap}[2][k]{#1+#2}{}\begin{wrap}{m}+n\end{wrap}",
        MathMode::Disp,
    );
    assert!(user_env_opt.issues().is_empty());
    assert_eq!(user_env_opt.emit_tape().count(), 5);

    // 5. `\substack` & plain-TeX `\matrix` propagate macro dependencies (`MacroReadSet`) across cached scopes!
    for wrapper in ["substack", "matrix"] {
        let init_src = format!(r"\def\foo{{a}}{{\{wrapper}{{\foo}}}}");
        let next_src = format!(r"\def\foo{{b}}{{\{wrapper}{{\foo}}}}");
        let mut sess = Session::with_text(&init_src, SessionOpts::default());
        sess.edit(Edit {
            delete: 9..10,
            insert: "b",
        });
        assert_eq!(sess.source(), next_src);
        assert_eq!(
            sess.snapshot().emit_tape(),
            compile_math(&next_src, MathMode::Disp).emit_tape(),
            "macro change inside \\{wrapper} must invalidate enclosing cached scope"
        );
    }

    // 6. `\substack{x}` & `\matrix{x}` remap synthetic spans back to exact original source offsets!
    let sub_src = r"\substack{x}";
    let sub_snap = compile_math(sub_src, MathMode::Disp);
    let sub_x = sub_snap
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('x'))
        .copied()
        .expect("found 'x' in \\substack{x}");
    assert_eq!(
        (sub_x.src_start, sub_x.src_end),
        (10, 11),
        "\\substack{{x}} 'x' span must map to original byte 10..11"
    );
    let sub_hit = sub_snap.hit_test(sub_x.u + sub_x.width / 2, sub_x.v + sub_x.ascent / 2);
    assert!(
        sub_hit.utf8_offset <= sub_src.len(),
        "hit_test offset {} exceeded source length {}",
        sub_hit.utf8_offset,
        sub_src.len()
    );
    assert_eq!((sub_hit.src_start, sub_hit.src_len), (10, 1));

    let mat_src = r"\matrix{x}";
    let mat_snap = compile_math(mat_src, MathMode::Disp);
    let mat_x = mat_snap
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('x'))
        .copied()
        .expect("found 'x' in \\matrix{x}");
    assert_eq!(
        (mat_x.src_start, mat_x.src_end),
        (8, 9),
        "\\matrix{{x}} 'x' span must map to original byte 8..9"
    );

    // 7. Changing optional default `[a]` -> `[b]` on `\newenvironment` invalidates cached expansions!
    let env_def_a = r"\newenvironment{foo}[1][a]{#1}{}\begin{foo}x\end{foo}";
    let env_def_b = r"\newenvironment{foo}[1][b]{#1}{}\begin{foo}x\end{foo}";
    let mut env_sess = Session::with_text(env_def_a, SessionOpts::default());
    let idx_a = env_def_a.find("[a]").unwrap() + 1;
    env_sess.edit(Edit {
        delete: idx_a..(idx_a + 1),
        insert: "b",
    });
    assert_eq!(env_sess.source(), env_def_b);
    assert_eq!(
        env_sess.snapshot().emit_tape(),
        compile_math(env_def_b, MathMode::Disp).emit_tape(),
        "changing optional default on \\newenvironment must invalidate cached expansion"
    );

    // 8. Macro-expanded brace groups (`\def\foo{{x}}\foo`) rebase child spans within source length!
    let mac_brace_src = r"\def\foo{{x}}\foo";
    let mac_brace_snap = compile_math(mac_brace_src, MathMode::Disp);
    let mac_x = mac_brace_snap
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('x'))
        .copied()
        .expect("found 'x' in \\def\\foo{{x}}\\foo");
    assert_eq!(
        (mac_x.src_start, mac_x.src_end),
        (13, 17),
        "expanded brace child span must map to macro invocation 13..17, got {}..{}",
        mac_x.src_start,
        mac_x.src_end
    );

    // 9. Mid-codepoint UTF-8 edit spans are rejected by `checked_edit` and safely normalized by `edit`!
    let mut utf8_sess = Session::with_text("α+β", SessionOpts::default());
    assert!(
        utf8_sess
            .checked_edit(Edit {
                delete: 1..1,
                insert: "x",
            })
            .is_err(),
        "mid-codepoint offset 1..1 inside 2-byte 'α' must return Err from checked_edit"
    );
    // `Session::edit` normalizes 1..1 -> 0..2 without panicking and matches cold compile!
    utf8_sess.edit(Edit {
        delete: 1..1,
        insert: "x",
    });
    assert_eq!(utf8_sess.source(), "x+β");
    assert_eq!(
        utf8_sess.snapshot().emit_tape(),
        compile_math("x+β", MathMode::Disp).emit_tape()
    );

    // 10. Inline math `$x+z$` inside `\text{a $x+z$ b}` preserves individual character spans!
    let inline_math_src = r"\text{a $x+z$ b}";
    let inline_snap = compile_math(inline_math_src, MathMode::Disp);
    let inline_tape = inline_snap.emit_tape();
    for (ch, expected_off) in [('x', 9u32), ('+', 10u32), ('z', 11u32)] {
        let cmd = inline_tape
            .as_slice()
            .iter()
            .find(|c| c.codepoint == u32::from(ch))
            .expect("found inline math char");
        assert_eq!(
            (cmd.src_start, cmd.src_end),
            (expected_off, expected_off + 1),
            "inline math char '{ch}' should map to {}..{}",
            expected_off,
            expected_off + 1
        );
    }

    // 11. `\gdef` inside wrapper environments (`\begin{equation}...\end{equation}`) propagates to caller!
    let eq_gdef_a = r"\begin{equation}\gdef\foo{a}x\end{equation}\foo";
    let eq_gdef_b = r"\begin{equation}\gdef\foo{b}x\end{equation}\foo";
    let mut eq_sess = Session::with_text(eq_gdef_a, SessionOpts::default());
    assert!(
        eq_sess.snapshot().issues().is_empty(),
        "\\gdef inside equation must propagate to trailing \\foo: {:?}",
        eq_sess.snapshot().issues()
    );
    assert_eq!(eq_sess.snapshot().emit_tape().count(), 2);
    let pos_gdef_a = eq_gdef_a.find("{a}").unwrap() + 1;
    eq_sess.edit(Edit {
        delete: pos_gdef_a..(pos_gdef_a + 1),
        insert: "b",
    });
    assert_eq!(
        eq_sess.snapshot().emit_tape(),
        compile_math(eq_gdef_b, MathMode::Disp).emit_tape()
    );

    // 12. `\edef` & `\xdef` expand replacement tokens at definition time!
    let edef_snap = compile_math(r"\def\a{x}\edef\b{\a}\def\a{z}\b", MathMode::Disp);
    let edef_tape = edef_snap.emit_tape();
    assert_eq!(edef_tape.count(), 1);
    assert_eq!(
        edef_tape.as_slice()[0].codepoint,
        u32::from('x'),
        "\\edef\\b{{\\a}} must retain definition-time expansion 'x', not 'z'"
    );
    let xdef_snap = compile_math(r"{\def\a{w}\xdef\b{\a}}\b", MathMode::Disp);
    assert!(xdef_snap.issues().is_empty());
    assert_eq!(
        xdef_snap.emit_tape().as_slice()[0].codepoint,
        u32::from('w')
    );

    // 13. Pathological recursive brace/arg macros (`\def\a{{\a}}\a`) stay bounded on a 512 KiB stack!
    let small_stack_res = std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            for pat in [
                r"\def\a{{\a}}\a",
                r"\def\a{\text{{\a}}}\a",
                r"\def\a{x_{\a}}\a",
                r"\def\a{\frac{\a}{1}}\a",
            ] {
                let s = compile_math(pat, MathMode::Disp);
                assert!(
                    !s.issues().is_empty(),
                    "recursive macro `{pat}` must report max-depth/macro-loop diagnostic"
                );
                let _ = s.emit_tape();
            }
        })
        .expect("spawn small-stack thread")
        .join();
    assert!(small_stack_res.is_ok(), "small-stack thread panicked");

    // 14. Active math alphabet (`\mathbf`, `\mathrm`, `\mathsf`, `{\rm ...}`) carries into scripts!
    let bf_script = compile_math(r"\mathbf{x_i}", MathMode::Disp);
    let bf_cmds = bf_script.emit_tape();
    assert_eq!(bf_cmds.count(), 2);
    assert_eq!(bf_cmds.as_slice()[0].slot, FontSlot::MainBold);
    assert_eq!(
        bf_cmds.as_slice()[1].slot,
        FontSlot::MainBold,
        "subscript `i` inside `\\mathbf{{x_i}}` must inherit MainBold"
    );

    let rm_script = compile_math(r"\mathrm{x_i}", MathMode::Disp);
    assert_eq!(
        rm_script.emit_tape().as_slice()[1].slot,
        FontSlot::MainRegular
    );

    let sf_script = compile_math(r"\mathsf{x^a}", MathMode::Disp);
    assert_eq!(
        sf_script.emit_tape().as_slice()[1].slot,
        FontSlot::SansRegular
    );

    // 15. `\DeclarePairedDelimiter{\abs}{|}{|}\abs[\Big]{x}` sizes both opening and closing delimiters!
    let paired_snap = compile_math(
        r"\DeclarePairedDelimiter{\abs}{|}{|}\abs[\Big]{x}",
        MathMode::Disp,
    );
    let p_cmds = paired_snap.emit_tape();
    assert_eq!(p_cmds.count(), 3);
    assert_eq!(
        (p_cmds.as_slice()[0].ascent, p_cmds.as_slice()[0].descent),
        (p_cmds.as_slice()[2].ascent, p_cmds.as_slice()[2].descent),
        "opening and closing \\Big paired delimiters must have matching vertical bounds"
    );
    assert!(
        p_cmds.as_slice()[0].ascent > p_cmds.as_slice()[1].ascent,
        "\\Big| should be taller than body 'x'"
    );

    // 16. 5,000 consecutive `\global` prefixes stay iterative on a 512 KiB thread stack!
    let many_globals = format!("{}\\def\\a{{x}}\\a", "\\global".repeat(5_000));
    let global_stack_res = std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(move || {
            let s = compile_math(&many_globals, MathMode::Disp);
            let t = s.emit_tape();
            assert_eq!(t.count(), 1);
            assert_eq!(t.as_slice()[0].codepoint, u32::from('x'));
        })
        .expect("spawn global-prefix stack thread")
        .join();
    assert!(global_stack_res.is_ok(), "5,000 \\global prefixes panicked");

    // 17. Wide `\overbrace` and `\xrightarrow` assemble multi-piece horizontal stretchers (`Size4Regular`)!
    let wide_brace = compile_math(r"\overbrace{a+b+c+d+e+f+h+i+k+l+m+n+o+p}", MathMode::Disp);
    let wb_tape = wide_brace.emit_tape();
    let size4_pieces = wb_tape
        .as_slice()
        .iter()
        .filter(|c| c.slot == FontSlot::Size4Regular)
        .count();
    assert!(
        size4_pieces >= 5,
        "wide \\overbrace must emit multi-piece horizontal assembly in Size4Regular, found {size4_pieces}"
    );

    let wide_arrow = compile_math(
        r"\xrightarrow{\text{long horizontal extensible arrow label}}",
        MathMode::Disp,
    );
    let wa_size4 = wide_arrow
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.slot == FontSlot::Size4Regular)
        .count();
    assert!(
        wa_size4 >= 3,
        "wide \\xrightarrow must emit multi-piece horizontal assembly in Size4Regular, found {wa_size4}"
    );

    // 18. Macro-expanded optional bracket arguments (`\def\a{\sqrt[12345]{x}}\a`) keep spans inside source!
    let opt_macro_src = r"\def\a{\sqrt[12345]{x}}\a";
    let opt_snap = compile_math(opt_macro_src, MathMode::Disp);
    let opt_len = opt_macro_src.len() as u32;
    for cmd in opt_snap.emit_tape().as_slice() {
        assert!(
            cmd.src_end <= opt_len && cmd.src_start <= cmd.src_end,
            "FlatCmd span {}..{} exceeded source length {}",
            cmd.src_start,
            cmd.src_end,
            opt_len
        );
    }
    let hit = opt_snap.hit_test(ONE_EM / 4, ONE_EM / 2);
    assert!(
        hit.utf8_offset <= opt_macro_src.len(),
        "hit_test returned out-of-bounds offset {} > {}",
        hit.utf8_offset,
        opt_macro_src.len()
    );

    // 19. Local shadowing after `\gdef` survives empty expanded `{}` groups (`\gdef\a{x}\def\a{w}\def\b{{}}\b\a`)!
    let shadow_snap = compile_math(r"\gdef\a{x}\def\a{w}\def\b{{}}\b\a", MathMode::Disp);
    let shadow_tape = shadow_snap.emit_tape();
    assert_eq!(shadow_tape.count(), 1);
    assert_eq!(
        shadow_tape.as_slice()[0].codepoint,
        u32::from('w'),
        "local \\def\\a{{w}} after \\gdef\\a{{x}} must not be clobbered by empty expanded group \\b"
    );

    let shadow_arg = compile_math(
        r"\gdef\a{x}\def\a{w}\def\b{{}}\frac{\b}{1}\a",
        MathMode::Disp,
    );
    let last_cp = shadow_arg.emit_tape().as_slice().last().unwrap().codepoint;
    assert_eq!(
        last_cp,
        u32::from('w'),
        "local \\def\\a{{w}} must survive expanded brace argument in read_math_arg_inner"
    );

    let inner_gdef = compile_math(
        r"\gdef\a{x}\def\a{w}\def\b{{\gdef\a{z}}}\b\a",
        MathMode::Disp,
    );
    assert_eq!(
        inner_gdef.emit_tape().as_slice()[0].codepoint,
        u32::from('z'),
        "explicit \\gdef inside expanded group \\b must propagate outward"
    );

    // 20. Exponential nested array preambles (`*{64}{*{64}{...}}`) stay bounded and report `preamble-limit`!
    let huge_pre = compile_math(
        r"\begin{array}{*{64}{*{64}{*{64}{*{64}{*{64}{c}}}}}}a\end{array}",
        MathMode::Disp,
    );
    assert!(
        huge_pre.issues().iter().any(|i| i.code == "preamble-limit"),
        "nested array preamble exceeding column budget must report preamble-limit issue"
    );
    assert!(huge_pre.emit_tape().count() >= 1);

    // 21. Dashed array rules (`:` column separator and `\hdashline`) emit multi-segment dashes!
    let solid_arr = compile_math(
        r"\begin{array}{c|c}\hline a&b\\\hline\end{array}",
        MathMode::Disp,
    );
    let dashed_arr = compile_math(
        r"\begin{array}{c:c}\hdashline a&b\\\hdashline\end{array}",
        MathMode::Disp,
    );
    let solid_rects = solid_arr
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::FillRect)
        .count();
    let dashed_rects = dashed_arr
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::FillRect)
        .count();
    assert_eq!(
        solid_rects, 3,
        "solid array has 2 hlines + 1 vline = 3 FillRects"
    );
    assert!(
        dashed_rects >= 8,
        "dashed array (`c:c` + 2 `\\hdashline`s) must emit multi-segment dashes, found {dashed_rects}"
    );

    // 22. Environments inside macro expansions (`\def\a{\begin{matrix}a&b\end{matrix}}\a`) render cleanly!
    let mac_mat_src = r"\def\a{\begin{matrix}a&b\\c&d\end{matrix}}\a";
    let mac_mat = compile_math(mac_mat_src, MathMode::Disp);
    assert!(
        mac_mat.issues().is_empty(),
        "macro-expanded matrix should have zero issues, got {:?}",
        mac_mat.issues()
    );
    let direct_mat = compile_math(r"\begin{matrix}a&b\\c&d\end{matrix}", MathMode::Disp);
    assert_eq!(mac_mat.bounds(), direct_mat.bounds());
    for cmd in mac_mat.emit_tape().as_slice() {
        assert_eq!(
            (cmd.src_start, cmd.src_end),
            (42, 44),
            "macro-expanded matrix items must map to `\\a` invocation span 42..44"
        );
    }

    let param_env = compile_math(
        r"\newcommand{\pvec}[2]{\begin{pmatrix}#1\\#2\end{pmatrix}}\pvec{x}{z}",
        MathMode::Disp,
    );
    assert!(param_env.issues().is_empty());
    let direct_pvec = compile_math(r"\begin{pmatrix}x\\z\end{pmatrix}", MathMode::Disp);
    assert_eq!(param_env.bounds(), direct_pvec.bounds());

    let nested_mac_env = compile_math(
        r"\def\n{\begin{pmatrix}\begin{matrix}1&2\end{matrix}&3\end{pmatrix}}\n",
        MathMode::Disp,
    );
    assert!(nested_mac_env.issues().is_empty());

    let cmd_grp = compile_math(r"\def\bg{\begingroup\bf x\endgroup}\bg z", MathMode::Disp);
    assert!(cmd_grp.issues().is_empty());
    let cg_cmds = cmd_grp.emit_tape();
    assert_eq!(cg_cmds.as_slice()[0].slot, FontSlot::MainBold);
    assert_eq!(cg_cmds.as_slice()[1].slot, FontSlot::MathItalic);

    // 23. Verbatim `\verb|abc|` & `\verb*|abc|` offset character spans past command + opening delimiter!
    let verb_snap = compile_math(r"\verb|abc|", MathMode::Disp);
    let v_cmds = verb_snap.emit_tape();
    assert_eq!(v_cmds.count(), 3);
    assert_eq!(
        (v_cmds.as_slice()[0].src_start, v_cmds.as_slice()[0].src_end),
        (6, 7)
    );
    assert_eq!(
        (v_cmds.as_slice()[1].src_start, v_cmds.as_slice()[1].src_end),
        (7, 8)
    );
    assert_eq!(
        (v_cmds.as_slice()[2].src_start, v_cmds.as_slice()[2].src_end),
        (8, 9)
    );
    assert!(!verb_snap.selection_rects(6..9).is_empty());

    let verb_star = compile_math(r"\verb*|abc|", MathMode::Disp);
    let vs_cmds = verb_star.emit_tape();
    assert_eq!(
        (
            vs_cmds.as_slice()[0].src_start,
            vs_cmds.as_slice()[0].src_end
        ),
        (7, 8)
    );
    assert_eq!(
        (
            vs_cmds.as_slice()[2].src_start,
            vs_cmds.as_slice()[2].src_end
        ),
        (9, 10)
    );

    let exp_verb = compile_math(r"\def\v{\verb|abc|}\v", MathMode::Disp);
    for cmd in exp_verb.emit_tape().as_slice() {
        assert_eq!((cmd.src_start, cmd.src_end), (18, 20));
    }

    // 24. SemanticCache validates nesting depth budget across incremental brace edits (801 <-> 800 pairs)!
    let deep801 = format!("{}x{}", "{".repeat(801), "}".repeat(801));
    let deep800 = format!("{}x{}", "{".repeat(800), "}".repeat(800));
    let mut depth_sess = Session::with_text(&deep801, SessionOpts::default());
    assert!(
        depth_sess
            .snapshot()
            .issues()
            .iter()
            .any(|i| i.code == "max-depth")
    );
    let snap800 = depth_sess.edit(Edit {
        delete: 0..deep801.len(),
        insert: &deep800,
    });
    let cold800 = compile_math(&deep800, MathMode::Disp);
    assert!(
        snap800.issues().is_empty(),
        "800 nested braces must render without stale max-depth, got {:?}",
        snap800.issues()
    );
    assert_eq!(
        snap800.emit_tape().as_slice(),
        cold800.emit_tape().as_slice()
    );

    let snap801_again = depth_sess.edit(Edit {
        delete: 0..deep800.len(),
        insert: &deep801,
    });
    let cold801 = compile_math(&deep801, MathMode::Disp);
    assert_eq!(snap801_again.issues().len(), cold801.issues().len());
    assert_eq!(
        snap801_again.emit_tape().as_slice(),
        cold801.emit_tape().as_slice()
    );

    // 25 & 26. `\sideset{_a^b}{_c^d}\sum` places right scripts beside `\sum` (not over/under),
    //          draws `\sum` once, and keeps every span inside `0..24`!
    let sideset_src = r"\sideset{_a^b}{_c^d}\sum";
    let sideset_snap = compile_math(sideset_src, MathMode::Disp);
    let ss_tape = sideset_snap.emit_tape();
    let ss_cmds = ss_tape.as_slice();
    assert_eq!(
        ss_cmds.len(),
        5,
        "expected b, a, sum, d, c (5 glyphs, single sum), got {}",
        ss_cmds.len()
    );
    for cmd in ss_cmds {
        assert!(
            cmd.src_end <= sideset_src.len() as u32 && cmd.src_start < cmd.src_end,
            "sideset span {}..{} out of bounds for len {}",
            cmd.src_start,
            cmd.src_end,
            sideset_src.len()
        );
    }
    let find_ss = |ch: char| {
        ss_cmds
            .iter()
            .find(|c| c.codepoint == u32::from(ch))
            .unwrap()
    };
    let sum_cmd = ss_cmds
        .iter()
        .find(|c| {
            c.codepoint != u32::from('a')
                && c.codepoint != u32::from('b')
                && c.codepoint != u32::from('c')
                && c.codepoint != u32::from('d')
        })
        .unwrap();
    assert_eq!((sum_cmd.src_start, sum_cmd.src_end), (20, 24));
    let d_cmd = find_ss('d');
    let c_cmd = find_ss('c');
    assert_eq!((d_cmd.src_start, d_cmd.src_end), (18, 19));
    assert_eq!((c_cmd.src_start, c_cmd.src_end), (16, 17));
    assert!(
        d_cmd.u >= sum_cmd.u + sum_cmd.width / 2 && c_cmd.u >= sum_cmd.u + sum_cmd.width / 2,
        "sideset right scripts `c` and `d` must sit to the right of `\\sum`, not centered above/below"
    );

    // 27. `\let\foo\sin\def\sin{x}\foo` freezes `\sin`'s built-in operator meaning at `\let` time!
    let let_sin = compile_math(r"\let\foo\sin\def\sin{x}\foo", MathMode::Disp);
    let direct_sin = compile_math(r"\sin", MathMode::Disp);
    assert_eq!(
        let_sin.emit_tape().count(),
        3,
        "\\foo must still render 3-letter operator `sin`, not `x`"
    );
    assert_eq!(let_sin.bounds(), direct_sin.bounds());

    // 28. Delimited macro arguments inside another macro's expansion ignore delimiters inside `{...}`!
    let exp_delim = compile_math(r"\def\f#1,#2{#1+#2}\def\m{\f{a,b},c}\m", MathMode::Disp);
    let direct_delim = compile_math(r"\def\f#1,#2{#1+#2}\f{a,b},c", MathMode::Disp);
    let expected_delim = compile_math(r"a,b+c", MathMode::Disp);
    let cps = |s: &formula_core::Snapshot| -> Vec<u32> {
        s.emit_tape()
            .as_slice()
            .iter()
            .map(|c| c.codepoint)
            .collect()
    };
    assert_eq!(cps(&exp_delim), cps(&expected_delim));
    assert_eq!(cps(&direct_delim), cps(&expected_delim));

    // 29. `\left ... \right` restores local macro bindings while allowing `\gdef` to escape!
    let lr_local = compile_math(r"\def\a{x}\left(\def\a{w}\a\right)\a", MathMode::Disp);
    let lr_expected = compile_math(r"\left(w\right)x", MathMode::Disp);
    assert_eq!(cps(&lr_local), cps(&lr_expected));

    let lr_global = compile_math(r"\def\a{x}\left(\gdef\a{z}\a\right)\a", MathMode::Disp);
    let lr_glob_expected = compile_math(r"\left(z\right)z", MathMode::Disp);
    assert_eq!(cps(&lr_global), cps(&lr_glob_expected));

    // 30. Stripping `\hline` / `\hdashline` / `\rowcolor` from a cell preserves cell-local scoping!
    let hline_cell = compile_math(
        r"\begin{array}{cc}\hline \def\a{x}\a & \a\end{array}",
        MathMode::Disp,
    );
    assert!(
        hline_cell.issues().iter().any(|i| i.code == "undefined-cs"),
        "local \\def\\a inside \\hline cell must not leak into sibling cell"
    );

    // 31. Multi-token delimited macro arguments match the complete delimiter sequence!
    let multi_delim = compile_math(r"\def\f#1ab{#1}\f xac ab", MathMode::Disp);
    let expected_xac = compile_math(r"xac", MathMode::Disp);
    assert_eq!(cps(&multi_delim), cps(&expected_xac));

    let braced_multi = compile_math(r"\def\f#1ab{#1}\f{ab}ab", MathMode::Disp);
    let expected_ab = compile_math(r"ab", MathMode::Disp);
    assert_eq!(cps(&braced_multi), cps(&expected_ab));

    // 32. User-defined single-character control-symbol macros (`\?`, `\!`) expand across math, arg, and text modes!
    let ctrl_sym = compile_math(
        r"\newcommand{\?}{x}\def\!{w}\? + \! + \frac{\?}{1} + \text{\?}",
        MathMode::Disp,
    );
    let expected_ctrl = compile_math(r"x + w + \frac{x}{1} + \text{x}", MathMode::Disp);
    assert!(ctrl_sym.issues().is_empty());
    assert_eq!(cps(&ctrl_sym), cps(&expected_ctrl));

    // 33. Unbraced multi-token macro arguments stay scoped to macro-style commands (`\frac`, `\sqrt`, `\overline`, `\mathbf`),
    //     while primitive scripts (`x^\a`) still consume only the first expanded atom!
    let geom = |s: &formula_core::Snapshot| {
        s.emit_tape()
            .as_slice()
            .iter()
            .map(|c| {
                (
                    c.op,
                    c.slot,
                    c.u,
                    c.v,
                    c.width,
                    c.ascent,
                    c.descent,
                    c.thickness,
                    c.scale,
                    c.codepoint,
                    c.ink,
                )
            })
            .collect::<Vec<_>>()
    };

    let unbraced_frac = compile_math(r"\def\a{xy}\def\b{z+1}\frac\a\b", MathMode::Disp);
    let braced_frac = compile_math(r"\frac{xy}{z+1}", MathMode::Disp);
    assert!(unbraced_frac.issues().is_empty());
    assert_eq!(unbraced_frac.bounds(), braced_frac.bounds());
    assert_eq!(geom(&unbraced_frac), geom(&braced_frac));

    let unbraced_sqrt = compile_math(r"\def\a{x+y}\sqrt\a + \overline\a", MathMode::Disp);
    let braced_sqrt = compile_math(r"\sqrt{x+y} + \overline{x+y}", MathMode::Disp);
    assert!(unbraced_sqrt.issues().is_empty());
    assert_eq!(unbraced_sqrt.bounds(), braced_sqrt.bounds());
    assert_eq!(geom(&unbraced_sqrt), geom(&braced_sqrt));

    let prim_sup = compile_math(r"\def\a{xy}x^\a", MathMode::Disp);
    let expected_prim_sup = compile_math(r"x^{x}y", MathMode::Disp);
    assert_eq!(prim_sup.bounds(), expected_prim_sup.bounds());
    assert_eq!(geom(&prim_sup), geom(&expected_prim_sup));

    let unbraced_rec = std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| compile_math(r"\def\a{\frac\a{1}}\a", MathMode::Disp))
        .expect("spawn 512KiB thread")
        .join()
        .expect("unbraced recursive \\frac must not overflow 512KiB stack");
    assert!(unbraced_rec.issues().iter().any(|i| i.code == "max-depth"));

    // 34. Macros supplying trailing `\limits`, subscripts, superscripts, and primes attach to the preceding base!
    let macro_limits = compile_math(r"\def\l{\limits}\sum\l_{n}^{N}", MathMode::Inline);
    let direct_limits = compile_math(r"\sum\limits_{n}^{N}", MathMode::Inline);
    assert!(macro_limits.issues().is_empty());
    assert_eq!(macro_limits.bounds(), direct_limits.bounds());
    assert_eq!(geom(&macro_limits), geom(&direct_limits));

    let macro_sub = compile_math(r"\def\p{_n}\def\q{^2 + 1}\sum\p + x\q", MathMode::Disp);
    let direct_sub = compile_math(r"\sum_n + x^2 + 1", MathMode::Disp);
    assert!(macro_sub.issues().is_empty());
    assert_eq!(macro_sub.bounds(), direct_sub.bounds());
    assert_eq!(geom(&macro_sub), geom(&direct_sub));

    // 35. `\providecommand` preserves built-in commands (`\sin`, `\frac`, `\alpha`) while providing undefined ones!
    let prov_builtin = compile_math(
        r"\providecommand{\sin}{x}\providecommand{\frac}[2]{#1}\providecommand{\myfallback}[1]{(#1)}\sin\alpha + \frac{1}{2} + \myfallback{z}",
        MathMode::Disp,
    );
    let expected_prov = compile_math(r"\sin\alpha + \frac{1}{2} + (z)", MathMode::Disp);
    assert!(prov_builtin.issues().is_empty());
    assert_eq!(prov_builtin.bounds(), expected_prov.bounds());
    assert_eq!(geom(&prov_builtin), geom(&expected_prov));

    // 36. Inline math `$...$` inside `\text{...}` isolates local `\def` while propagating `\gdef`!
    let text_inline_local = compile_math(r"\def\a{x}\text{$\def\a{w}\a$ $\a$}", MathMode::Disp);
    let expected_text_local = compile_math(r"\text{$w$ $x$}", MathMode::Disp);
    assert!(text_inline_local.issues().is_empty());
    assert_eq!(cps(&text_inline_local), cps(&expected_text_local));

    let text_inline_global = compile_math(r"\def\a{x}\text{$\gdef\a{w}\a$ $\a$}\a", MathMode::Disp);
    let expected_text_global = compile_math(r"\text{$w$ $w$}w", MathMode::Disp);
    assert!(text_inline_global.issues().is_empty());
    assert_eq!(cps(&text_inline_global), cps(&expected_text_global));

    // 37. Auto-sized `\left...\middle...\right` delimiters (single-glyph and multi-piece assemblies)
    //     preserve exact opening/middle/closing source spans for `emit_tape`, `hit_test`, and `selection_rects`!
    let delim_snap = compile_math(r"\left(x\right)", MathMode::Disp);
    let delim_tape = delim_snap.emit_tape();
    let open_cmd = delim_tape.as_slice().first().expect("open paren");
    let close_cmd = delim_tape.as_slice().last().expect("close paren");
    assert_eq!((open_cmd.src_start, open_cmd.src_end), (0, 6));
    assert_eq!((close_cmd.src_start, close_cmd.src_end), (7, 14));
    let close_hit = delim_snap.hit_test(
        close_cmd.u + close_cmd.width / 2,
        close_cmd.v + (close_cmd.ascent - close_cmd.descent) / 2,
    );
    assert!(
        close_hit.utf8_offset >= 7,
        "clicking closing paren must not snap to byte 0: {close_hit:?}"
    );
    assert!(
        !delim_snap.selection_rects(13..14).is_empty(),
        "selecting ')' in \\left(x\\right) must produce a highlight"
    );

    let tall_src = r"\left(\begin{matrix}a\\b\\c\\d\\e\end{matrix}\right)";
    let tall_snap = compile_math(tall_src, MathMode::Disp);
    let tall_tape = tall_snap.emit_tape();
    let tall_close = tall_tape.as_slice().last().expect("tall close piece");
    let right_off = tall_src.find(r"\right)").unwrap() as u32;
    assert_eq!(
        (tall_close.src_start, tall_close.src_end),
        (right_off, tall_src.len() as u32)
    );
    assert!(
        !tall_snap
            .selection_rects(tall_src.len() - 1..tall_src.len())
            .is_empty()
    );

    // 38. `$...$` inside `\text{...}` in Display mode defaults to inline math style (`\textstyle`)
    //     while allowing explicit `\displaystyle` inside `$...$`!
    let text_dollar = compile_math(r"\text{$\sum_{n=1}^{N} + \frac{a}{b}$}", MathMode::Disp);
    let text_explicit = compile_math(
        r"\text{$\textstyle\sum_{n=1}^{N} + \frac{a}{b}$}",
        MathMode::Disp,
    );
    assert_eq!(text_dollar.bounds(), text_explicit.bounds());
    assert_eq!(geom(&text_dollar), geom(&text_explicit));

    let text_disp_override =
        compile_math(r"\text{$\displaystyle\sum_{n=1}^{N}$}", MathMode::Inline);
    assert!(
        text_disp_override.bounds().ascent > text_dollar.bounds().ascent,
        "explicit \\displaystyle inside $...$ must still place limits above/below"
    );

    // 39. Exponential macro argument-doubling (`\def\a#1{\a{#1#1}}\a{x}`) and `\edef` doubling
    //     terminate deterministically with a recoverable `macro-buffer` diagnostic!
    let arg_bomb = compile_math(r"\def\a#1{\a{#1#1}}\a{x}", MathMode::Disp);
    assert!(
        arg_bomb.issues().iter().any(|i| i.code == "macro-buffer"),
        "expected macro-buffer diagnostic, got {:?}",
        arg_bomb.issues()
    );

    let mut edef_bomb_src = String::from(r"\def\a{xx}");
    for _ in 0..20 {
        edef_bomb_src.push_str(r"\edef\a{\a\a}");
    }
    edef_bomb_src.push_str(r"\a");
    let edef_bomb = compile_math(&edef_bomb_src, MathMode::Disp);
    assert!(
        edef_bomb.issues().iter().any(|i| i.code == "macro-buffer"),
        "expected macro-buffer diagnostic on \\edef doubling, got {:?}",
        edef_bomb.issues()
    );

    // 40. `\begin{array}{c}a\end{array}` clears the final column's intercolumn gap while keeping 5pt left/right edge padding!
    let single_a = compile_math("a", MathMode::Disp);
    let arr_1col = compile_math(r"\begin{array}{c}a\end{array}", MathMode::Disp);
    let ten_pt = ONE_EM; // 10pt == 1em at 10pt design size
    assert!(
        (arr_1col.bounds().width - (single_a.bounds().width + ten_pt)).abs() <= 4,
        "1-col array width ({}) should equal char width ({}) + 10pt edge pad ({})",
        arr_1col.bounds().width,
        single_a.bounds().width,
        ten_pt
    );

    // 41. `\begin{math}...\end{math}` inside a Display session explicitly establishes Inline math style!
    let env_math = compile_math(
        r"\begin{math}\sum_{n=1}^{N} + \frac{a}{b}\end{math}",
        MathMode::Disp,
    );
    let direct_inline = compile_math(r"\sum_{n=1}^{N} + \frac{a}{b}", MathMode::Inline);
    assert!(env_math.issues().is_empty());
    assert_eq!(env_math.bounds(), direct_inline.bounds());
    assert_eq!(geom(&env_math), geom(&direct_inline));

    // 42. `\overset` and `\underset` preserve braced single-atom relation/binary spacing (`a\overset{x}{=}b`),
    //     while double-braced `{{=}}` still suppresses relation spacing as `Ord`!
    let overset_rel = compile_math(r"a\overset{x}{=}b", MathMode::Disp);
    let overset_ord = compile_math(r"a\overset{x}{{=}}b", MathMode::Disp);
    assert!(
        overset_rel.bounds().width > overset_ord.bounds().width,
        "\\overset{{x}}{{=}} ({}) must preserve thick relation spacing vs Ord ({})",
        overset_rel.bounds().width,
        overset_ord.bounds().width
    );
    let underset_bin = compile_math(r"a\underset{x}{+}b", MathMode::Disp);
    let underset_ord = compile_math(r"a\underset{x}{{+}}b", MathMode::Disp);
    assert!(
        underset_bin.bounds().width > underset_ord.bounds().width,
        "\\underset{{x}}{{+}} ({}) must preserve medium binary spacing vs Ord ({})",
        underset_bin.bounds().width,
        underset_ord.bounds().width
    );

    // 43. Starred cases (`cases*`, `dcases*`, `rcases*`, `drcases*`) lower column 0 in math mode
    //     and column 1 in upright text mode with word spaces preserved!
    let dcases_star = compile_math(r"\begin{dcases*}x&if $x>0$\end{dcases*}", MathMode::Disp);
    let dcases_explicit = compile_math(
        r"\begin{dcases}x&\text{if $x>0$}\end{dcases}",
        MathMode::Disp,
    );
    assert!(dcases_star.issues().is_empty());
    assert_eq!(dcases_star.bounds(), dcases_explicit.bounds());
    assert_eq!(geom(&dcases_star), geom(&dcases_explicit));

    // 44. Array preamble `@{...}` and `!{...}` preserve and render intercolumn/edge material,
    //     suppress `\arraycolsep` beside `@{...}` (unless separated by a rule), skip omitted
    //     trailing columns on short rows, and track `MacroEnv` dependencies!
    let arr_at_src = r"\begin{array}{r@{=}l}a&b\\c&d\end{array}";
    let arr_at = compile_math(arr_at_src, MathMode::Disp);
    assert!(arr_at.issues().is_empty());
    assert_eq!(
        cps(&arr_at),
        vec![
            u32::from('a'),
            u32::from('='),
            u32::from('b'),
            u32::from('c'),
            u32::from('='),
            u32::from('d'),
        ]
    );
    for cmd in arr_at.emit_tape().as_slice() {
        assert!(
            cmd.src_start <= cmd.src_end && cmd.src_end <= arr_at_src.len() as u32,
            "invalid span in array @{{=}}: {cmd:?}"
        );
    }

    let one_w = compile_math("1", MathMode::Disp).bounds().width;
    let arr_tight = compile_math(r"\begin{array}{@{}c@{}}1\end{array}", MathMode::Disp);
    assert!(
        (arr_tight.bounds().width - one_w).abs() <= 4,
        "@{{}}c@{{}} width ({}) must equal bare '1' width ({})",
        arr_tight.bounds().width,
        one_w
    );
    let arr_cc = compile_math(r"\begin{array}{cc}1&1\end{array}", MathMode::Disp);
    let arr_bang = compile_math(r"\begin{array}{c!{}c}1&1\end{array}", MathMode::Disp);
    let arr_at_empty = compile_math(r"\begin{array}{c@{}c}1&1\end{array}", MathMode::Disp);
    let arr_rule_at = compile_math(r"\begin{array}{c|@{}c}1&1\end{array}", MathMode::Disp);
    assert!(
        (arr_bang.bounds().width - arr_cc.bounds().width).abs() <= 4,
        "c!{{}}c must retain 2\\arraycolsep"
    );
    assert!(
        (arr_cc.bounds().width - arr_at_empty.bounds().width - ONE_EM).abs() <= 8,
        "c@{{}}c must remove 10pt (1em) intercolumn gap"
    );
    assert!(
        (arr_rule_at.bounds().width - arr_at_empty.bounds().width - ONE_EM / 2).abs() <= 8,
        "c|@{{}}c must retain 5pt (0.5em) before the rule"
    );

    let arr_short = compile_math(r"\begin{array}{cc@{3}}1\\1&1\end{array}", MathMode::Disp);
    assert_eq!(
        cps(&arr_short)
            .into_iter()
            .filter(|&c| c == u32::from('3'))
            .count(),
        1,
        "short row stopping before column 2 must not render trailing @{{3}}"
    );

    let mut mac_arr_sess = Session::with_text(
        r"\def\sep{+}\begin{array}{c@{\sep}c}a&b\end{array}",
        SessionOpts::default(),
    );
    assert_eq!(
        cps(mac_arr_sess.snapshot()),
        vec![u32::from('a'), u32::from('+'), u32::from('b')]
    );
    let edited_mac_arr = mac_arr_sess.edit(Edit {
        delete: 9..10,
        insert: "-",
    });
    assert_eq!(
        cps(edited_mac_arr),
        vec![u32::from('a'), u32::from('\u{2212}'), u32::from('b')]
    );

    // 45. Tall extensible `\sqrt{...}` and `\left\lceil...\right\rceil` emit distinct
    //     bottom, extender, and top assembly piece codepoints in `Size4Regular`!
    let tall_sqrt = compile_math(
        r"\sqrt{\begin{matrix}a\\b\\c\\d\\e\\f\\h\end{matrix}}",
        MathMode::Disp,
    );
    let sqrt_pieces: Vec<u32> = tall_sqrt
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar && c.slot == FontSlot::Size4Regular)
        .map(|c| c.codepoint)
        .collect();
    assert!(
        sqrt_pieces.len() >= 3,
        "expected multi-piece radical assembly in Size4Regular, got {sqrt_pieces:?}"
    );
    assert!(
        !sqrt_pieces.contains(&u32::from('\u{221A}')),
        "extensible radical assembly must not fall back to repeated U+221A: {sqrt_pieces:?}"
    );
    assert_eq!(
        sqrt_pieces.first().copied(),
        Some(u32::from('\u{23B7}')),
        "radical bottom piece must be U+23B7"
    );
    assert_eq!(
        sqrt_pieces.last().copied(),
        Some(u32::from('\u{E001}')),
        "radical top corner piece must be U+E001"
    );
    assert!(
        sqrt_pieces[1..sqrt_pieces.len() - 1]
            .iter()
            .all(|&cp| cp == u32::from('\u{E000}')),
        "radical extender pieces must be U+E000: {sqrt_pieces:?}"
    );

    let tall_ceil = compile_math(
        r"\left\lceil\begin{matrix}a\\b\\c\\d\\e\\f\end{matrix}\right\rceil",
        MathMode::Disp,
    );
    let ceil_pieces: Vec<u32> = tall_ceil
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar && c.slot == FontSlot::Size4Regular)
        .map(|c| c.codepoint)
        .collect();
    assert!(ceil_pieces.contains(&u32::from('\u{23A1}')));
    assert!(ceil_pieces.contains(&u32::from('\u{23A2}')));
    assert!(ceil_pieces.contains(&u32::from('\u{23A4}')));
    assert!(ceil_pieces.contains(&u32::from('\u{23A5}')));

    // 46. `\Braket` / `\braket` / `\Set` / `\set` split `|` (and `||` / `\|` for `\Braket`/`\Set`)
    //     only outside nested brace scopes and `\left...\right` groups!
    let nested_braket = compile_math(r"\Braket{\frac{a|b}{c}|d}", MathMode::Disp);
    let explicit_braket = compile_math(
        r"\left\langle{\frac{a|b}{c}}\,\middle|\,{d}\right\rangle",
        MathMode::Disp,
    );
    assert!(
        nested_braket.issues().is_empty(),
        "nested bar inside \\Braket{{\\frac{{a|b}}{{c}}|d}} must not emit diagnostics: {:?}",
        nested_braket.issues()
    );
    assert_eq!(cps(&nested_braket), cps(&explicit_braket));
    assert_eq!(nested_braket.bounds(), explicit_braket.bounds());

    let double_braket = compile_math(r"\Braket{a||b\|c}", MathMode::Disp);
    assert!(double_braket.issues().is_empty());
    assert_eq!(
        cps(&double_braket),
        vec![
            u32::from('\u{27E8}'),
            u32::from('a'),
            u32::from('\u{2016}'),
            u32::from('b'),
            u32::from('\u{2016}'),
            u32::from('c'),
            u32::from('\u{27E9}'),
        ]
    );

    let lr_braket = compile_math(r"\Braket{\left|x\right||w}", MathMode::Disp);
    assert!(
        lr_braket.issues().is_empty(),
        "\\left|x\\right| inside \\Braket must stay intact: {:?}",
        lr_braket.issues()
    );

    // 47. `\genfrac` accepts empty delimiter braces `{}` (and empty delimiter macros) without
    //     spurious `missing-delim` diagnostics, while `\left{}` still flags `missing-delim`!
    let genfrac_empty = compile_math(r"\genfrac{}{}{0pt}{}{a}{b}", MathMode::Disp);
    assert!(
        genfrac_empty.issues().is_empty(),
        "\\genfrac{{}}{{}}{{0pt}}{{}}{{a}}{{b}} must not emit diagnostics: {:?}",
        genfrac_empty.issues()
    );
    assert_eq!(cps(&genfrac_empty), vec![u32::from('a'), u32::from('b')]);

    let genfrac_mac = compile_math(r"\def\d{}\genfrac\d{)}{0pt}{0}{a}{b}", MathMode::Disp);
    assert!(genfrac_mac.issues().is_empty());
    assert_eq!(
        cps(&genfrac_mac),
        vec![u32::from('a'), u32::from('b'), u32::from(')')]
    );

    let bad_left_empty = compile_math(r"\left{}x\right)", MathMode::Disp);
    assert!(
        bad_left_empty
            .issues()
            .iter()
            .any(|i| i.code == "missing-delim"),
        "\\left{{}} must still report missing-delim"
    );

    // 48. `\mathchoice` splices its active branch into the surrounding math list (TeX §731),
    //     preserving `Rel`/`Bin` spacing, `Bin -> Ord` context conversion, inner `{{=}}` `Ord`
    //     suppression, and branch-scoped `\color` / size restoration!
    let mc_rel = compile_math(r"a\mathchoice{=}{=}{=}{=}b", MathMode::Disp);
    let direct_rel = compile_math(r"a=b", MathMode::Disp);
    assert_eq!(mc_rel.bounds(), direct_rel.bounds());
    assert_eq!(geom(&mc_rel), geom(&direct_rel));

    let mc_bin = compile_math(r"a\mathchoice{+}{+}{+}{+}b", MathMode::Inline);
    let direct_bin = compile_math(r"a+b", MathMode::Inline);
    assert_eq!(mc_bin.bounds(), direct_bin.bounds());
    assert_eq!(geom(&mc_bin), geom(&direct_bin));

    let mc_unary = compile_math(r"\mathchoice{+}{+}{+}{+}x", MathMode::Disp);
    let direct_unary = compile_math(r"+x", MathMode::Disp);
    assert_eq!(mc_unary.bounds(), direct_unary.bounds());
    assert_eq!(geom(&mc_unary), geom(&direct_unary));

    let mc_empty = compile_math(r"+\mathchoice{}{}{}{}x", MathMode::Disp);
    assert_eq!(mc_empty.bounds(), direct_unary.bounds());
    assert_eq!(geom(&mc_empty), geom(&direct_unary));

    let mc_inner_ord = compile_math(r"a\mathchoice{{=}}{{=}}{{=}}{{=}}b", MathMode::Disp);
    let direct_ord = compile_math(r"a{=}b", MathMode::Disp);
    assert_eq!(mc_inner_ord.bounds(), direct_ord.bounds());
    assert_eq!(geom(&mc_inner_ord), geom(&direct_ord));

    let mc_color = compile_math(r"a\mathchoice{\color{red}=}{=}{=}{=}b", MathMode::Disp);
    let mc_color_cmds = mc_color.emit_tape();
    assert_eq!(
        mc_color_cmds.as_slice()[1].ink,
        PaintToken::Semantic(ThemeSlot::TokenRed)
    );
    assert_eq!(mc_color_cmds.as_slice()[2].ink, PaintToken::Inherit);

    // 49. Shared expansion budgets across recursively lowered scopes and cached subtrees:
    //     branching user-environment recursion (`4^N`) and finite-depth Billion-Laughs DAGs
    //     terminate deterministically with `"macro-loop"` / `"macro-buffer"` diagnostics!
    let env_branch_bomb = compile_math(
        r"\newenvironment{a}{\begin{a}\end{a}\begin{a}\end{a}\begin{a}\end{a}\begin{a}\end{a}}{}\begin{a}\end{a}",
        MathMode::Disp,
    );
    assert!(
        env_branch_bomb
            .issues()
            .iter()
            .any(|i| matches!(i.code, "macro-loop" | "macro-buffer")),
        "expected shared expansion/buffer limit issue for branching user-env bomb, got {:?}",
        env_branch_bomb.issues()
    );
    assert!(env_branch_bomb.issues().len() <= 16);
    let _ = env_branch_bomb.emit_tape();

    let dag_bomb_src = r"\newenvironment{e8}{x}{}\newenvironment{e7}{\begin{e8}\end{e8}\begin{e8}\end{e8}\begin{e8}\end{e8}\begin{e8}\end{e8}}{}\newenvironment{e6}{\begin{e7}\end{e7}\begin{e7}\end{e7}\begin{e7}\end{e7}\begin{e7}\end{e7}}{}\newenvironment{e5}{\begin{e6}\end{e6}\begin{e6}\end{e6}\begin{e6}\end{e6}\begin{e6}\end{e6}}{}\newenvironment{e4}{\begin{e5}\end{e5}\begin{e5}\end{e5}\begin{e5}\end{e5}\begin{e5}\end{e5}}{}\newenvironment{e3}{\begin{e4}\end{e4}\begin{e4}\end{e4}\begin{e4}\end{e4}\begin{e4}\end{e4}}{}\newenvironment{e2}{\begin{e3}\end{e3}\begin{e3}\end{e3}\begin{e3}\end{e3}\begin{e3}\end{e3}}{}\newenvironment{e1}{\begin{e2}\end{e2}\begin{e2}\end{e2}\begin{e2}\end{e2}\begin{e2}\end{e2}}{}\begin{e1}\end{e1}";
    let dag_bomb = compile_math(dag_bomb_src, MathMode::Disp);
    assert!(
        dag_bomb.issues().iter().any(|i| i.code == "macro-loop"),
        "expected macro-loop issue for finite-depth DAG bomb, got {:?}",
        dag_bomb.issues()
    );
    let _ = dag_bomb.emit_tape();

    // 50. Optional math arguments (`[...]`, `\root...\of`, `\braket` segments) isolate local
    //     macro assignments while still propagating `\gdef` / `\xdef`!
    let opt_sqrt = compile_math(r"\def\a{x}\sqrt[\def\a{w}2]{\a}\a", MathMode::Disp);
    let expected_opt_sqrt = compile_math(r"\sqrt[2]{x}x", MathMode::Disp);
    assert_eq!(cps(&opt_sqrt), cps(&expected_opt_sqrt));
    assert_eq!(opt_sqrt.bounds(), expected_opt_sqrt.bounds());

    let opt_xarrow = compile_math(r"\def\a{x}\xrightarrow[\def\a{w}2]{\a}\a", MathMode::Disp);
    let expected_opt_xarrow = compile_math(r"\xrightarrow[2]{x}x", MathMode::Disp);
    assert_eq!(cps(&opt_xarrow), cps(&expected_opt_xarrow));
    assert_eq!(opt_xarrow.bounds(), expected_opt_xarrow.bounds());

    let opt_root = compile_math(r"\def\a{x}\root \def\a{w}2 \of {\a}\a", MathMode::Disp);
    assert_eq!(cps(&opt_root), cps(&expected_opt_sqrt));

    let opt_gdef = compile_math(r"\def\a{x}\sqrt[\gdef\a{w}2]{\a}\a", MathMode::Disp);
    let expected_opt_gdef = compile_math(r"\sqrt[2]{w}w", MathMode::Disp);
    assert_eq!(cps(&opt_gdef), cps(&expected_opt_gdef));

    // Incremental dependency check: editing outer `\def\a{x}` -> `\def\a{z}` still updates
    // sibling scopes when `[...]` overrides `\a` locally!
    let mut opt_sess = Session::with_text(
        r"\def\a{x}\sqrt[\def\a{w}\a]{1}{\a}",
        SessionOpts::default(),
    );
    assert_eq!(
        cps(opt_sess.snapshot()),
        cps(&compile_math(r"\sqrt[w]{1}{x}", MathMode::Disp))
    );
    let edited_opt = opt_sess.edit(Edit {
        delete: 7..8,
        insert: "z",
    });
    assert_eq!(
        cps(edited_opt),
        cps(&compile_math(r"\sqrt[w]{1}{z}", MathMode::Disp))
    );

    // 51. Side-script italic correction & large-operator extent baseline drops (TeX Rule 18a):
    //     - Ordinary slanted characters (`f^2`, `f_2`) add `italic_corr` (`0.05 em`) to `sup`
    //       (`0.55 em`) and leave `sub` at `advance` (`0.50 em`).
    //     - Large operators (`\int_2^3` inline) keep `sup` at `advance` (`0.55 em`), pull `sub`
    //       left by `italic_corr` (`0.55 - 0.15 = 0.40 em`), and compute baseline drops from the
    //       operator's height/depth (`+0.625 em` up, `-0.44 em` down).
    //     - Operator names (`\log_2`) behave like character bases (`-0.247 em`, matching `x_2`).
    let stub = formula_core::StubFont::default();
    let f_sup = formula_core::compile_with_font(r"f^2", MathMode::Inline, &stub);
    let f_sup_cmds = f_sup.emit_tape();
    let f_sup_two = f_sup_cmds
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('2'))
        .unwrap();
    assert!(
        (f_sup_two.u - (ONE_EM * 55 / 100)).abs() <= 4,
        "f^2 sup u expected ~0.55 em, got {}",
        f_sup_two.u as f64 / ONE_EM as f64
    );

    let f_sub = formula_core::compile_with_font(r"f_2", MathMode::Inline, &stub);
    let f_sub_cmds = f_sub.emit_tape();
    let f_sub_two = f_sub_cmds
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('2'))
        .unwrap();
    assert!(
        (f_sub_two.u - (ONE_EM / 2)).abs() <= 4,
        "f_2 sub u expected ~0.50 em, got {}",
        f_sub_two.u as f64 / ONE_EM as f64
    );

    let int_side = formula_core::compile_with_font(r"\int_2^3", MathMode::Inline, &stub);
    let int_cmds = int_side.emit_tape();
    let int_sup = int_cmds
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('3'))
        .unwrap();
    let int_sub = int_cmds
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('2'))
        .unwrap();
    assert!(
        (int_sup.u - (ONE_EM * 55 / 100)).abs() <= 4,
        "\\int^3 sup u expected ~0.55 em, got {}",
        int_sup.u as f64 / ONE_EM as f64
    );
    assert!(
        (int_sub.u - (ONE_EM * 40 / 100)).abs() <= 4,
        "\\int_2 sub u expected ~0.40 em, got {}",
        int_sub.u as f64 / ONE_EM as f64
    );
    assert!(
        (int_sup.v - (ONE_EM * 625 / 1000)).abs() <= 8,
        "\\int^3 sup v expected ~+0.625 em, got {}",
        int_sup.v as f64 / ONE_EM as f64
    );
    assert!(
        (int_sub.v - (-(ONE_EM * 44 / 100))).abs() <= 8,
        "\\int_2 sub v expected ~-0.44 em, got {}",
        int_sub.v as f64 / ONE_EM as f64
    );

    // Also verify bundled OpenType `NewCMMath` font preserves `f^2 > f_2` and `\int^3 > \int_2`!
    let bf_sup = compile_math(r"f^2", MathMode::Inline);
    let bf_sub = compile_math(r"f_2", MathMode::Inline);
    assert!(bf_sup.emit_tape().as_slice()[1].u > bf_sub.emit_tape().as_slice()[1].u);
    let bint = compile_math(r"\int_2^3", MathMode::Inline);
    let bint_tape = bint.emit_tape();
    assert!(bint_tape.as_slice()[1].u > bint_tape.as_slice()[2].u);

    let log_sub = compile_math(r"\log_2", MathMode::Inline);
    let x_sub = compile_math(r"x_2", MathMode::Inline);
    let log_two_v = log_sub
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('2'))
        .unwrap()
        .v;
    let x_two_v = x_sub
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('2'))
        .unwrap()
        .v;
    assert_eq!(log_two_v, x_two_v);

    // 52. Iterative raw-token flattening and CST traversal: 30,000-deep nested braces in
    //     `\def\a{...}` and direct input never overflow a 2 MB thread stack!
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let stub = formula_core::StubFont::default();
            let deep_def = format!("\\def\\a{{{}x{}}}", "{".repeat(30_000), "}".repeat(30_000));
            let snap_def = formula_core::compile_with_font(&deep_def, MathMode::Disp, &stub);
            assert!(snap_def.issues().is_empty());
            let _ = snap_def.emit_tape();

            let deep_call = format!("{deep_def}\\a");
            let snap_call = formula_core::compile_with_font(&deep_call, MathMode::Disp, &stub);
            assert!(
                snap_call
                    .issues()
                    .iter()
                    .any(|i| matches!(i.code, "macro-buffer" | "max-depth")),
                "expected recoverable macro-buffer/max-depth issue when expanding 30k-deep macro, got {:?}",
                snap_call.issues()
            );
            let _ = snap_call.emit_tape();

            let deep_direct = format!("{}x{}", "{".repeat(30_000), "}".repeat(30_000));
            let snap_direct = formula_core::compile_with_font(&deep_direct, MathMode::Disp, &stub);
            assert!(
                snap_direct.issues().iter().any(|i| i.code == "max-depth"),
                "expected recoverable max-depth issue on 30k-deep braces, got {:?}",
                snap_direct.issues()
            );
            let _ = snap_direct.emit_tape();
        })
        .unwrap()
        .join()
        .expect("30,000-deep macro definition/expansion must not overflow 2 MB stack");

    // 53. Brace-protected `]` / `[` inside macro-expanded optional math arguments (`\sqrt`,
    //     `\xrightarrow`) and unbraced interval brackets (`\sqrt[[0,1)]{x}`)!
    let mac_sqrt_close = compile_math(r"\def\f{\sqrt[{]}]{x}}\f", MathMode::Disp);
    let dir_sqrt_close = compile_math(r"\sqrt[{]}]{x}", MathMode::Disp);
    assert!(
        mac_sqrt_close.issues().is_empty(),
        "unexpected issues on \\def\\f{{\\sqrt[{{]}}]{{x}}}}\\f: {:?}",
        mac_sqrt_close.issues()
    );
    assert_eq!(cps(&mac_sqrt_close), cps(&dir_sqrt_close));
    assert_eq!(mac_sqrt_close.bounds(), dir_sqrt_close.bounds());

    let mac_sqrt_open = compile_math(r"\def\f{\sqrt[{[}]{x}}\f", MathMode::Disp);
    let dir_sqrt_open = compile_math(r"\sqrt[{[}]{x}", MathMode::Disp);
    assert!(mac_sqrt_open.issues().is_empty());
    assert_eq!(cps(&mac_sqrt_open), cps(&dir_sqrt_open));
    assert_eq!(mac_sqrt_open.bounds(), dir_sqrt_open.bounds());

    let mac_xarrow_close = compile_math(r"\def\f{\xrightarrow[{]}]{x}}\f", MathMode::Disp);
    let dir_xarrow_close = compile_math(r"\xrightarrow[{]}]{x}", MathMode::Disp);
    assert!(mac_xarrow_close.issues().is_empty());
    assert_eq!(cps(&mac_xarrow_close), cps(&dir_xarrow_close));
    assert_eq!(mac_xarrow_close.bounds(), dir_xarrow_close.bounds());

    let interval_sqrt = compile_math(r"\sqrt[[0,1)]{x}", MathMode::Disp);
    assert!(interval_sqrt.issues().is_empty());
    assert!(cps(&interval_sqrt).contains(&u32::from('[')));
    assert!(cps(&interval_sqrt).contains(&u32::from('x')));

    // 54. Explicit box widths and alignments (`\makebox`, `\framebox`, `\mathmakebox`):
    //     `\makebox[3em][r]{x}` produces a `3.0 em` box with `x` (`0.5 em` in `StubFont`) at
    //     `2.5 em`; `[l]` places `x` at `0.0 em`; `[c]` places `x` at `1.25 em`!
    let stub = formula_core::StubFont::default();
    let w_it = formula_core::compile_with_font("x", MathMode::Inline, &stub)
        .bounds()
        .width;
    let mb_r = formula_core::compile_with_font(r"\makebox[3em][r]{x}z", MathMode::Inline, &stub);
    assert!(mb_r.issues().is_empty());
    assert_eq!(mb_r.bounds().width, 3 * ONE_EM + w_it);
    let mb_r_tape = mb_r.emit_tape();
    let x_cmd = mb_r_tape
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('x'))
        .unwrap();
    let z_cmd = mb_r_tape
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('z'))
        .unwrap();
    assert_eq!(x_cmd.u, 2 * ONE_EM + ONE_EM / 2);
    assert_eq!(z_cmd.u, 3 * ONE_EM);

    let mb_l = formula_core::compile_with_font(r"\makebox[3em][l]{x}", MathMode::Inline, &stub);
    assert_eq!(mb_l.bounds().width, 3 * ONE_EM);
    assert_eq!(mb_l.emit_tape().as_slice()[0].u, 0);

    let mb_c = formula_core::compile_with_font(r"\makebox[3em][c]{x}", MathMode::Inline, &stub);
    assert_eq!(mb_c.bounds().width, 3 * ONE_EM);
    assert_eq!(mb_c.emit_tape().as_slice()[0].u, ONE_EM + ONE_EM / 4);

    let fb_r = formula_core::compile_with_font(r"\framebox[3em][r]{x}", MathMode::Inline, &stub);
    let fb_nat = formula_core::compile_with_font(r"\fbox{x}", MathMode::Inline, &stub);
    assert!(fb_r.bounds().width > fb_nat.bounds().width + 2 * ONE_EM);

    let mmb_r =
        formula_core::compile_with_font(r"\mathmakebox[3em][r]{x}", MathMode::Inline, &stub);
    assert_eq!(mmb_r.bounds().width, 3 * ONE_EM);
    assert_eq!(mmb_r.emit_tape().as_slice()[0].u, 3 * ONE_EM - w_it);

    // 55. `multline`, `multline*`, and `multlined` preserve left-aligned first row, centered
    //     middle rows, right-aligned last row, and `\shoveleft` / `\shoveright` overrides!
    let w_a = formula_core::compile_with_font("a", MathMode::Disp, &stub)
        .bounds()
        .width;
    let w_cc = formula_core::compile_with_font("cc", MathMode::Disp, &stub)
        .bounds()
        .width;
    let w_bbbb = formula_core::compile_with_font("bbbb", MathMode::Disp, &stub)
        .bounds()
        .width;
    let w_dddd = formula_core::compile_with_font("dddd", MathMode::Disp, &stub)
        .bounds()
        .width;

    let ml_two = formula_core::compile_with_font(
        r"\begin{multline}a\\bbbb\end{multline}",
        MathMode::Disp,
        &stub,
    );
    assert_eq!(ml_two.bounds().width, w_bbbb);
    let ml_two_tape = ml_two.emit_tape();
    let ml_a = ml_two_tape
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('a') || c.codepoint == 0x1D44E)
        .unwrap();
    assert_eq!(ml_a.u, 0, "multline first row must be flush left at u = 0");

    let ml_three = formula_core::compile_with_font(
        r"\begin{multline*}a\\cc\\dddd\end{multline*}",
        MathMode::Disp,
        &stub,
    );
    assert_eq!(ml_three.bounds().width, w_dddd);
    let ml_three_tape = ml_three.emit_tape();
    let row0_a = ml_three_tape
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('a') || c.codepoint == 0x1D44E)
        .unwrap();
    let row1_c = ml_three_tape
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('c') || c.codepoint == 0x1D450)
        .unwrap();
    assert_eq!(row0_a.u, 0);
    assert_eq!(row1_c.u, (w_dddd - w_cc) / 2);

    let ml_last_short = formula_core::compile_with_font(
        r"\begin{multlined}bbbb\\a\end{multlined}",
        MathMode::Disp,
        &stub,
    );
    let last_a = ml_last_short
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('a') || c.codepoint == 0x1D44E)
        .unwrap()
        .u;
    assert_eq!(
        last_a,
        w_bbbb - w_a,
        "multlined last row must be flush right"
    );

    let ml_shove = formula_core::compile_with_font(
        r"\begin{multline}bbbb\\\shoveright{a}\\bbbb\end{multline}",
        MathMode::Disp,
        &stub,
    );
    let shoved_a = ml_shove
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('a') || c.codepoint == 0x1D44E)
        .unwrap()
        .u;
    assert_eq!(shoved_a, w_bbbb - w_a);

    // 56. Reusing `ComposeCache` across `compose_root` calls with distinct `MathFont`s (even
    //     sharing identical `MathConstants` or differing only on non-ASCII symbols) invalidates
    //     both `frames` and `table_cells` while retaining hits for the same font!
    struct CustomAdvFont {
        consts: formula_core::MathConstants,
        x_adv: f32,
        aleph_adv: f32,
    }
    impl formula_core::MathFont for CustomAdvFont {
        fn glyph(&self, ch: char) -> Option<formula_core::GlyphMetrics> {
            let mut gm = formula_core::StubFont::default().glyph(ch)?;
            if cps_is_x_or_aleph(ch, true) {
                gm.advance = self.x_adv;
                gm.italic_correction = 0.0;
            } else if cps_is_x_or_aleph(ch, false) {
                gm.advance = self.aleph_adv;
                gm.italic_correction = 0.0;
            }
            Some(gm)
        }
        fn constants(&self) -> &formula_core::MathConstants {
            &self.consts
        }
    }

    let font_half = CustomAdvFont {
        consts: formula_core::MathConstants::default(),
        x_adv: 0.5,
        aleph_adv: 0.5,
    };
    let font_one = CustomAdvFont {
        consts: formula_core::MathConstants::default(),
        x_adv: 1.0,
        aleph_adv: 0.5,
    };
    let font_aleph_wide = CustomAdvFont {
        consts: formula_core::MathConstants::default(),
        x_adv: 1.0,
        aleph_adv: 1.5,
    };

    let mut shared_sem_cache = formula_core::semantic::SemanticCache::new();
    let mut shared_comp_cache = formula_core::ComposeCache::new();
    let (cst_x, _) = formula_core::parse_cst("x");
    let (sem_x, _, _) = formula_core::semantic::lower_cst(&cst_x, &mut shared_sem_cache);

    let (f_half_1, _, _) = formula_core::compose_root(
        &sem_x,
        &font_half,
        formula_core::semantic::MathLevel::Inline,
        &mut shared_comp_cache,
    );
    assert_eq!(f_half_1.bounds.width, ONE_EM / 2);
    let (f_half_2, _, stats_same) = formula_core::compose_root(
        &sem_x,
        &font_half,
        formula_core::semantic::MathLevel::Inline,
        &mut shared_comp_cache,
    );
    assert_eq!(f_half_2.bounds.width, ONE_EM / 2);
    assert!(stats_same.frame_hits > 0);

    let (f_one, _, _) = formula_core::compose_root(
        &sem_x,
        &font_one,
        formula_core::semantic::MathLevel::Inline,
        &mut shared_comp_cache,
    );
    assert_eq!(f_one.bounds.width, ONE_EM);

    // Also verify `table_cells` reuse with the same font and invalidation on `\aleph` font change!
    let (cst_mat1, _) = formula_core::parse_cst(r"\begin{matrix}\aleph & 1\\ 2 & 3\end{matrix}");
    let (sem_mat1, _, _) = formula_core::semantic::lower_cst(&cst_mat1, &mut shared_sem_cache);
    let _ = formula_core::compose_root(
        &sem_mat1,
        &font_one,
        formula_core::semantic::MathLevel::Disp,
        &mut shared_comp_cache,
    );
    let (cst_mat2, _) = formula_core::parse_cst(r"\begin{matrix}\aleph & 1\\ 2 & 4\end{matrix}");
    let (sem_mat2, _, _) = formula_core::semantic::lower_cst(&cst_mat2, &mut shared_sem_cache);
    let (mat_narrow, _, mat_same_stats) = formula_core::compose_root(
        &sem_mat2,
        &font_one,
        formula_core::semantic::MathLevel::Disp,
        &mut shared_comp_cache,
    );
    assert_eq!(mat_same_stats.cells_reused, 3);
    let (mat_wide, _, mat_switched_stats) = formula_core::compose_root(
        &sem_mat2,
        &font_aleph_wide,
        formula_core::semantic::MathLevel::Disp,
        &mut shared_comp_cache,
    );
    assert_eq!(mat_switched_stats.cells_reused, 0);
    assert_eq!(mat_wide.bounds.width - mat_narrow.bounds.width, ONE_EM);

    // 57. Declarations inside `\left...\middle...\right` (`\scriptstyle`, `\large`, `\color`, `\bf`)
    //     persist across `\middle` segments and onto `\middle` / `\right`, while restoring after `\right`
    //     (and braced `{\scriptstyle a}` before `\middle` stays local to its brace group)!
    let mid_decl = compile_math(
        r"\left(\scriptstyle\color{red}\bf a\middle|b\right)c",
        MathMode::Disp,
    );
    let mid_tape = mid_decl.emit_tape();
    let mid_chars: Vec<_> = mid_tape
        .as_slice()
        .iter()
        .filter(|cmd| cmd.op == FlatOp::DrawChar)
        .collect();
    // `[ '(', 'a' (bold), '|', 'b' (bold), ')', 'c' (italic) ]`
    assert_eq!(mid_chars.len(), 6);
    assert_eq!(mid_chars[0].scale, ONE_EM);
    assert_eq!(mid_chars[0].ink, PaintToken::Inherit);
    assert_eq!(mid_chars[1].scale, mid_chars[3].scale);
    assert!(
        mid_chars[3].scale < ONE_EM,
        "`b` after `\\middle|` must keep `\\scriptstyle` sizing"
    );
    assert_eq!(
        mid_chars[1].slot,
        FontSlot::MainBold,
        "`a` gets `\\bf` declaration"
    );
    assert_eq!(
        mid_chars[3].slot,
        FontSlot::MainBold,
        "`b` after `\\middle|` must keep `\\bf` declaration"
    );
    assert_eq!(
        mid_chars[2].ink,
        PaintToken::Semantic(ThemeSlot::TokenRed),
        "`\\middle|` inherits active `\\color{{red}}`"
    );
    assert_eq!(
        mid_chars[3].ink,
        PaintToken::Semantic(ThemeSlot::TokenRed),
        "`b` after `\\middle|` inherits active `\\color{{red}}`"
    );
    assert_eq!(
        mid_chars[4].ink,
        PaintToken::Semantic(ThemeSlot::TokenRed),
        "`\\right)` inherits active `\\color{{red}}`"
    );
    assert_eq!(
        mid_chars[5].scale, ONE_EM,
        "`c` after `\\right)` restores enclosing display/text scale"
    );
    assert_eq!(
        mid_chars[5].slot,
        FontSlot::MathItalic,
        "`c` after `\\right)` restores enclosing math italic font"
    );
    assert_eq!(
        mid_chars[5].ink,
        PaintToken::Inherit,
        "`c` after `\\right)` restores enclosing ink"
    );

    let mid_braced = compile_math(r"\left({\scriptstyle a}\middle|b\right)", MathMode::Disp);
    let mid_braced_chars: Vec<_> = mid_braced
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|cmd| cmd.op == FlatOp::DrawChar)
        .copied()
        .collect();
    assert_eq!(
        mid_braced_chars[3].scale, ONE_EM,
        "braced `{{\\scriptstyle a}}` must not leak across `\\middle|`"
    );

    // 58. Lowercase `braket` commands (`\bra`, `\ket`, `\braket`, `\set`, `\ketbra`) keep ordinary
    //     natural-size delimiters on tall arguments, whereas uppercase `\Bra`, `\Ket`, `\Braket`,
    //     `\Set`, and `\Ketbra` stretch via `\left...\right`!
    let bra_lc = compile_math(r"\bra{\frac{a}{b}}", MathMode::Disp);
    let bra_uc = compile_math(r"\Bra{\frac{a}{b}}", MathMode::Disp);
    let bra_lc_open = bra_lc.emit_tape().as_slice()[0];
    let bra_uc_open = bra_uc.emit_tape().as_slice()[0];
    assert_eq!(bra_lc_open.slot, FontSlot::MainRegular);
    assert!(
        bra_uc.bounds().ascent + bra_uc.bounds().descent
            > bra_lc.bounds().ascent + bra_lc.bounds().descent
            || bra_uc_open.slot != bra_lc_open.slot,
        "uppercase `\\Bra` stretches delimiter while lowercase `\\bra` stays natural size"
    );
    assert_eq!(
        compile_math(r"x\bra{a}", MathMode::Inline).bounds().width,
        compile_math(r"x\mathinner{\langle{a}|}", MathMode::Inline)
            .bounds()
            .width,
        "`\\bra` must space as `\\mathinner`"
    );

    let ket_lc = compile_math(r"\ket{\frac{a}{b}}", MathMode::Disp);
    let ket_uc = compile_math(r"\Ket{\frac{a}{b}}", MathMode::Disp);
    let ket_lc_close = *ket_lc.emit_tape().as_slice().last().unwrap();
    let ket_uc_close = *ket_uc.emit_tape().as_slice().last().unwrap();
    assert_eq!(ket_lc_close.slot, FontSlot::MainRegular);
    assert_ne!(ket_uc_close.slot, FontSlot::MainRegular);

    let braket_lc = compile_math(r"\braket{\frac{a}{b}|\frac{c}{d}}", MathMode::Disp);
    let braket_uc = compile_math(r"\Braket{\frac{a}{b}|\frac{c}{d}}", MathMode::Disp);
    assert_eq!(
        braket_lc.emit_tape().as_slice()[0].slot,
        FontSlot::MainRegular
    );
    assert_ne!(
        braket_uc.emit_tape().as_slice()[0].slot,
        FontSlot::MainRegular
    );

    let set_lc = compile_math(r"\set{x|\frac{a}{b}>0}", MathMode::Disp);
    let set_uc = compile_math(r"\Set{x|\frac{a}{b}>0}", MathMode::Disp);
    assert_eq!(set_lc.emit_tape().as_slice()[0].slot, FontSlot::MainRegular);
    assert_ne!(set_uc.emit_tape().as_slice()[0].slot, FontSlot::MainRegular);

    let ketbra_lc = compile_math(r"\ketbra{\frac{a}{b}}{c}", MathMode::Disp);
    let ketbra_uc = compile_math(r"\Ketbra{\frac{a}{b}}{c}", MathMode::Disp);
    assert_eq!(
        ketbra_lc.emit_tape().as_slice()[0].slot,
        FontSlot::MainRegular
    );
    assert_ne!(
        ketbra_uc.emit_tape().as_slice()[0].slot,
        FontSlot::MainRegular
    );

    // 59. Unbraced math-alphabet arguments (`a\boldsymbol=b`, `\boldsymbol\sum_n^N`) preserve
    //     their underlying `Rel` / `OpAtom` class and `\limits` placement, whereas braced
    //     `a\boldsymbol{=}b` and `\boldsymbol{\sum}_n^N` form an ordinary `{...}` group!
    let rel_unbraced = compile_math(r"a\boldsymbol=b", MathMode::Disp);
    let rel_braced = compile_math(r"a\boldsymbol{=}b", MathMode::Disp);
    assert!(
        rel_unbraced.bounds().width > rel_braced.bounds().width + ONE_EM / 4,
        "unbraced `a\\boldsymbol=b` must keep thick relation spaces while braced `a\\boldsymbol{{=}}b` is Ord"
    );

    let sum_unbraced = compile_math(r"\boldsymbol\sum_n^N", MathMode::Disp);
    let sum_braced = compile_math(r"\boldsymbol{\sum}_n^N", MathMode::Disp);
    assert!(
        sum_unbraced.bounds().ascent + sum_unbraced.bounds().descent
            > sum_braced.bounds().ascent + sum_braced.bounds().descent,
        "display-mode unbraced `\\boldsymbol\\sum_n^N` must place limits above/below while braced places side scripts"
    );

    let sum_nolim = compile_math(r"\boldsymbol\sum\nolimits_n^N", MathMode::Disp);
    assert!(
        sum_nolim.bounds().ascent + sum_nolim.bounds().descent
            < sum_unbraced.bounds().ascent + sum_unbraced.bounds().descent,
        "`\\nolimits` after unbraced `\\boldsymbol\\sum` must switch to side scripts"
    );

    // 60. Explicit fraction thicknesses preserve their parsed unit domain: physical `1pt` stays
    //     `1pt` under `\Large`, while font-relative `0.1em` scales with `\Large`!
    let gf_norm_pt = compile_math(r"\genfrac{}{}{1pt}{}{a}{b}", MathMode::Disp);
    let gf_large_pt = compile_math(r"\Large\genfrac{}{}{1pt}{}{a}{b}", MathMode::Disp);
    let rule_norm_pt = gf_norm_pt
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::FillRect)
        .unwrap()
        .thickness;
    let rule_large_pt = gf_large_pt
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::FillRect)
        .unwrap()
        .thickness;
    let ref_rule_pt = compile_math(r"\Large\rule{1pt}{1pt}", MathMode::Disp)
        .emit_tape()
        .as_slice()[0]
        .thickness;
    assert_eq!(
        rule_large_pt, rule_norm_pt,
        "physical `1pt` fraction thickness must not scale with `\\Large`"
    );
    assert_eq!(rule_large_pt, ref_rule_pt);

    let above_norm_pt = compile_math(r"{a \above 1pt b}", MathMode::Disp);
    let above_large_pt = compile_math(r"\Large{a \above 1pt b}", MathMode::Disp);
    let ab_th_norm = above_norm_pt
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::FillRect)
        .unwrap()
        .thickness;
    let ab_th_large = above_large_pt
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::FillRect)
        .unwrap()
        .thickness;
    assert_eq!(ab_th_large, ab_th_norm);

    let gf_norm_em = compile_math(r"\genfrac{}{}{0.1em}{}{a}{b}", MathMode::Disp);
    let gf_large_em = compile_math(r"\Large\genfrac{}{}{0.1em}{}{a}{b}", MathMode::Disp);
    let rule_norm_em = gf_norm_em
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::FillRect)
        .unwrap()
        .thickness;
    let rule_large_em = gf_large_em
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::FillRect)
        .unwrap()
        .thickness;
    assert!(
        rule_large_em > rule_norm_em,
        "font-relative `0.1em` fraction thickness must scale with `\\Large`"
    );
}

fn cps_is_x_or_aleph(ch: char, check_x: bool) -> bool {
    if check_x {
        matches!(ch, 'x' | '\u{1D465}')
    } else {
        ch == '\u{2135}'
    }
}

#[test]
fn systematic_self_review_preserved_options_units_envs_and_commands() {
    // 1. Open PR review threads:
    //    - `\fcolorbox[model]{border}[bg_model]{bg}{body}` second optional `[bg_model]`
    //    - `\overbracket[rule_thickness][arm_len]{body}` / `\underbracket` optional dimensions
    let fcb = compile_math(r"\fcolorbox[rgb]{1,0,0}[rgb]{0,1,0}{hi}", MathMode::Inline);
    assert!(fcb.issues().is_empty(), "issues: {:?}", fcb.issues());
    let fcb_tape = fcb.emit_tape();
    let bg_fill = fcb_tape
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::FillRect)
        .expect("fcolorbox background FillRect");
    let border_stroke = fcb_tape
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::StrokeRect)
        .expect("fcolorbox border StrokeRect");
    assert_eq!(bg_fill.ink, PaintToken::FixedSrgb(0, 255, 0, 255));
    assert_eq!(border_stroke.ink, PaintToken::FixedSrgb(255, 0, 0, 255));

    let ob_thick = compile_math(r"\overbracket[2pt][5pt]{x+w}", MathMode::Disp);
    let ob_thin = compile_math(r"\overbracket[0.5pt][1pt]{x+w}", MathMode::Disp);
    assert!(ob_thick.issues().is_empty());
    assert!(ob_thin.issues().is_empty());
    assert!(
        ob_thick.bounds().ascent > ob_thin.bounds().ascent,
        "`\\overbracket[2pt][5pt]` must produce taller bracket/arm geometry than `\\overbracket[0.5pt][1pt]`"
    );

    // 2. Preserved `[...]` options on `\nicefrac`, `\cancel`, `\enclose`, `\mathclap`,
    //    `\llap` vs `\mathllap`, `\smash`, and `\sqrt` (`\uproot` / `\leftroot` / empty `[]`).
    let nf_rm = compile_math(r"\nicefrac[\mathrm]{ab}{cd}", MathMode::Inline);
    let nf_def = compile_math(r"\nicefrac{ab}{cd}", MathMode::Inline);
    assert!(nf_rm.issues().is_empty());
    let nf_rm_chars: Vec<_> = nf_rm
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .copied()
        .collect();
    let nf_def_chars: Vec<_> = nf_def
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .copied()
        .collect();
    assert_eq!(nf_rm_chars[0].slot, FontSlot::MainRegular);
    assert_eq!(nf_def_chars[0].slot, FontSlot::MathItalic);

    let can_red = compile_math(r"\cancel[color=red]{x}", MathMode::Inline);
    assert!(can_red.issues().is_empty());
    let slant_line = can_red
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| matches!(c.op, FlatOp::FillContour | FlatOp::DrawLine))
        .copied()
        .expect("cancel diagonal contour");
    assert_eq!(slant_line.ink, PaintToken::Semantic(ThemeSlot::TokenRed));

    let enc_partial = compile_math(
        r"\enclose{top right}[mathcolor=blue, data-padding=4pt]{x}",
        MathMode::Inline,
    );
    assert!(
        enc_partial.issues().is_empty(),
        "issues: {:?}",
        enc_partial.issues()
    );
    let enc_tape = enc_partial.emit_tape();
    assert_eq!(
        enc_tape
            .as_slice()
            .iter()
            .filter(|c| c.op == FlatOp::StrokeRect)
            .count(),
        0,
        "partial 2-side enclose must emit individual RuleBars rather than a 4-side StrokeRect"
    );
    assert_eq!(
        enc_tape
            .as_slice()
            .iter()
            .filter(|c| c.op == FlatOp::FillRect)
            .count(),
        2,
        "top + right enclose must emit exactly 2 RuleBar FillRects"
    );

    let mclap_disp = compile_math(r"\mathclap[\displaystyle]{\sum_n x_n}", MathMode::Inline);
    let mclap_inline = compile_math(r"\mathclap{\sum_n x_n}", MathMode::Inline);
    assert_eq!(mclap_disp.bounds().width, 0);
    assert!(
        mclap_disp.bounds().ascent > mclap_inline.bounds().ascent,
        "`\\mathclap[\\displaystyle]` in inline mode must typeset `\\sum_n` with display limits"
    );

    let smash_bad = compile_math(r"\smash[z]{x}", MathMode::Inline);
    assert!(
        smash_bad.issues().iter().any(|i| i.code == "bad-opt"),
        "invalid `\\smash[z]` option must report `bad-opt`: {:?}",
        smash_bad.issues()
    );

    let sqrt_empty_idx = compile_math(r"\sqrt[]{x}", MathMode::Disp);
    let sqrt_plain = compile_math(r"\sqrt{x}", MathMode::Disp);
    assert_eq!(
        sqrt_empty_idx.bounds(),
        sqrt_plain.bounds(),
        "`\\sqrt[]{{x}}` must match `\\sqrt{{x}}` without stray placeholder root index"
    );
    let sqrt_shifted = compile_math(r"\sqrt[\uproot{4}\leftroot{-3}3]{x}", MathMode::Disp);
    let sqrt_unshifted = compile_math(r"\sqrt[3]{x}", MathMode::Disp);
    assert!(sqrt_shifted.issues().is_empty());
    let deg3_shifted = sqrt_shifted
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::DrawChar && c.codepoint == u32::from('3'))
        .copied()
        .unwrap();
    let deg3_unshifted = sqrt_unshifted
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::DrawChar && c.codepoint == u32::from('3'))
        .copied()
        .unwrap();
    assert!(
        deg3_shifted.u > deg3_unshifted.u && deg3_shifted.v > deg3_unshifted.v,
        "`\\uproot{{4}}\\leftroot{{-3}}` must shift root index `'3'` right and up"
    );

    // 3. Preserved `SemDim` unit domains (`pt` vs `em` under `\Large`) & glue skipping (`plus`/`minus`).
    let bbox_norm_pt = compile_math(r"\bbox[border: 2pt solid red]{x}", MathMode::Disp);
    let bbox_large_pt = compile_math(r"\Large\bbox[border: 2pt solid red]{x}", MathMode::Disp);
    let b_th_norm = bbox_norm_pt
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::StrokeRect)
        .unwrap()
        .thickness;
    let b_th_large = bbox_large_pt
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::StrokeRect)
        .unwrap()
        .thickness;
    assert_eq!(
        b_th_large, b_th_norm,
        "physical `2pt` `\\bbox` border must not scale with `\\Large`"
    );

    let bbox_norm_em = compile_math(r"\bbox[border: 0.2em solid red]{x}", MathMode::Disp);
    let bbox_large_em = compile_math(r"\Large\bbox[border: 0.2em solid red]{x}", MathMode::Disp);
    let b_em_norm = bbox_norm_em
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::StrokeRect)
        .unwrap()
        .thickness;
    let b_em_large = bbox_large_em
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::StrokeRect)
        .unwrap()
        .thickness;
    assert!(
        b_em_large > b_em_norm,
        "font-relative `0.2em` `\\bbox` border must scale with `\\Large`"
    );

    let hskip_glue = compile_math(r"a\hskip 1em plus 2pt minus 1pt b", MathMode::Inline);
    let hskip_plain = compile_math(r"a\hskip 1em b", MathMode::Inline);
    assert!(hskip_glue.issues().is_empty());
    assert_eq!(
        hskip_glue.bounds().width,
        hskip_plain.bounds().width,
        "`plus ... minus ...` glue spec after `\\hskip` must be consumed rather than set as text"
    );

    // 4. Environments (`psmallmatrix`, `bsmallmatrix*[r]`, `crampedsubarray`, `lgathered`,
    //    `spreadlines`, `empheq`, `multlined[t][10em]`, `numcases`, and `colortbl`).
    let psm = compile_math(
        r"\begin{psmallmatrix}a & b\\ c & d\end{psmallmatrix}",
        MathMode::Inline,
    );
    assert!(psm.issues().is_empty(), "issues: {:?}", psm.issues());
    let bsm_r = compile_math(
        r"\begin{bsmallmatrix*}[r]1 & -2\\ 10 & 3\end{bsmallmatrix*}",
        MathMode::Inline,
    );
    assert!(bsm_r.issues().is_empty(), "issues: {:?}", bsm_r.issues());

    let spread_tall = compile_math(
        r"\begin{spreadlines}{2em}\begin{gathered}a\\b\end{gathered}\end{spreadlines}",
        MathMode::Disp,
    );
    let spread_norm = compile_math(r"\begin{gathered}a\\b\end{gathered}", MathMode::Disp);
    assert!(spread_tall.issues().is_empty());
    assert!(
        spread_tall.bounds().ascent + spread_tall.bounds().descent
            > spread_norm.bounds().ascent + spread_norm.bounds().descent + ONE_EM,
        "`spreadlines{{2em}}` must increase inter-row spacing"
    );

    let empheq_snap = compile_math(
        r"\begin{empheq}[left=\empheqlbrace]{align}a&=1\\b&=2\end{empheq}",
        MathMode::Disp,
    );
    assert!(
        empheq_snap.issues().is_empty(),
        "issues: {:?}",
        empheq_snap.issues()
    );

    let mlined_wide = compile_math(
        r"\begin{multlined}[t][10em]a\\b\end{multlined}",
        MathMode::Disp,
    );
    assert!(mlined_wide.issues().is_empty());
    assert!(mlined_wide.bounds().width >= 10 * ONE_EM);

    let colortbl_snap = compile_math(
        r"\begin{array}{>{\columncolor{blue}}c >{\color{red}}l<{!}} x & w \\ \cellcolor{green} z & q \end{array}",
        MathMode::Disp,
    );
    assert!(
        colortbl_snap.issues().is_empty(),
        "issues: {:?}",
        colortbl_snap.issues()
    );
    let ct_tape = colortbl_snap.emit_tape();
    assert!(
        ct_tape.as_slice().iter().any(
            |c| c.op == FlatOp::FillRect && c.ink == PaintToken::Semantic(ThemeSlot::TokenBlue)
        ),
        "`\\columncolor{{blue}}` must emit a blue cell background FillRect"
    );
    assert!(
        ct_tape
            .as_slice()
            .iter()
            .any(|c| c.op == FlatOp::FillRect
                && c.ink == PaintToken::Semantic(ThemeSlot::TokenGreen)),
        "`\\cellcolor{{green}}` must override cell background with green FillRect"
    );
    assert!(
        ct_tape
            .as_slice()
            .iter()
            .any(|c| c.op == FlatOp::DrawChar && c.codepoint == u32::from('!')),
        "`<{{!}}` column trailer must inject `!` into column 2 cells"
    );

    // 5. Conflated & newly added commands (`\boxed` display style, `\centernot` Rel spacing,
    //    `\dots` lookahead, `\coloneqq`, `\ce` reaction arrows, `\style` class preservation,
    //    `\phantom` selection_rects, and `{\color{red} a \choose b}` delimiter ink).
    let boxed_frac = compile_math(r"\boxed{\frac{1}{2}}", MathMode::Inline);
    let fbox_frac = compile_math(r"\fbox{$\frac{1}{2}$}", MathMode::Inline);
    assert!(
        boxed_frac.bounds().ascent > fbox_frac.bounds().ascent,
        "`\\boxed` must typeset its math argument in `\\displaystyle` even in inline mode"
    );

    let cnot_rel = compile_math(r"a\centernot{\implies}b", MathMode::Disp);
    let ord_cnot = compile_math(r"a{\centernot{\implies}}b", MathMode::Disp);
    assert!(
        cnot_rel.bounds().width > ord_cnot.bounds().width,
        "`\\centernot{{\\implies}}` must preserve `Rel` thick spacing"
    );

    let dots_comma = compile_math(r"1,\dots,n", MathMode::Inline);
    let dots_plus = compile_math(r"1+\dots+n", MathMode::Inline);
    let comma_dot_cp = dots_comma
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| matches!(c.codepoint, 0x2026 | 0x22EF))
        .unwrap()
        .codepoint;
    let plus_dot_cp = dots_plus
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| matches!(c.codepoint, 0x2026 | 0x22EF))
        .unwrap()
        .codepoint;
    assert_eq!(
        comma_dot_cp, 0x2026,
        "`1,\\dots,n` must select `\\ldots` (U+2026)"
    );
    assert_eq!(
        plus_dot_cp, 0x22EF,
        "`1+\\dots+n` must select `\\cdots` (U+22EF)"
    );

    let coloneqq_snap = compile_math(r"a \coloneqq b \dblcolon c", MathMode::Disp);
    assert!(
        coloneqq_snap.issues().is_empty(),
        "issues: {:?}",
        coloneqq_snap.issues()
    );

    let ce_rxn = compile_math(
        r"\ce{2H2 + O2 <=> 2H2O ->[H+][\Delta] H3O+}",
        MathMode::Disp,
    );
    assert!(
        ce_rxn.issues().is_empty(),
        "`\\ce` reaction arrows must lower and compose cleanly: {:?}",
        ce_rxn.issues()
    );
    assert!(
        ce_rxn
            .emit_tape()
            .as_slice()
            .iter()
            .all(|c| !(0xE408..=0xE42E).contains(&c.codepoint)),
        "PUA `mhchem` arrow codepoints (`U+E408`..`U+E42E`) must be lowered to real glyphs/RuleBars"
    );

    let style_rel = compile_math(r"a\style{color: red}{=}b", MathMode::Disp);
    let plain_rel = compile_math(r"a=b", MathMode::Disp);
    assert_eq!(
        style_rel.bounds().width,
        plain_rel.bounds().width,
        "`\\style{{color: red}}{{=}}` must preserve `Rel` spacing"
    );

    let ph_src = r"x+\phantom{abc}+w";
    let ph_snap = compile_math(ph_src, MathMode::Inline);
    let ph_start = ph_src.find(r"\phantom").unwrap();
    let ph_rects = ph_snap.selection_rects(ph_start..ph_start + r"\phantom{abc}".len());
    assert!(
        !ph_rects.is_empty(),
        "`selection_rects` over `\\phantom{{abc}}` must highlight the phantom box via CaretStop"
    );

    let choose_color = compile_math(r"{\color{red} a \choose b}", MathMode::Disp);
    let cc_chars: Vec<_> = choose_color
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .copied()
        .collect();
    assert_eq!(
        cc_chars.first().unwrap().ink,
        PaintToken::Inherit,
        "opening `(` before `\\color{{red}}` in `{{a \\choose b}}` keeps enclosing ink"
    );
    assert_eq!(
        cc_chars.last().unwrap().ink,
        PaintToken::Semantic(ThemeSlot::TokenRed),
        "closing `)` after `\\color{{red}}` in `{{a \\choose b}}` inherits red ink"
    );

    // 6. Incremental `Session::edit` equivalence across newly added features!
    let mut sess = Session::with_text(
        r"\fcolorbox[rgb]{1,0,0}[rgb]{0,1,0}{a} + \ce{A <=> B} + \overbracket[1pt][3pt]{x+1}",
        SessionOpts {
            mode: MathMode::Disp,
            ..SessionOpts::default()
        },
    );
    let pos_x = sess.source().find("x+1").unwrap();
    let edited_tape = sess
        .edit(Edit {
            delete: pos_x..pos_x + 3,
            insert: "z^2+w",
        })
        .emit_tape();
    let cold_snap = compile_math(sess.source(), MathMode::Disp);
    assert_eq!(edited_tape.as_slice(), cold_snap.emit_tape().as_slice());

    // 7. `\skew` 3-arg accent displacement + braced `{\hat}` + source span preservation,
    //    plus `amsmath` uppercase double accents (`\Hat{\Hat{x}}`).
    let hat_plain = compile_math(r"\hat{x}", MathMode::Inline);
    let skew_unbraced = compile_math(r"\skew{10}\hat{x}", MathMode::Inline);
    let skew_braced = compile_math(r"\skew{10}{\hat}{x}", MathMode::Inline);
    assert!(
        skew_unbraced.issues().is_empty(),
        "issues: {:?}",
        skew_unbraced.issues()
    );
    assert!(
        skew_braced.issues().is_empty(),
        "issues: {:?}",
        skew_braced.issues()
    );
    assert_eq!(skew_unbraced.bounds().width, hat_plain.bounds().width);
    assert_eq!(skew_braced.bounds().width, hat_plain.bounds().width);
    let hat_u_plain = hat_plain
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == 0x0302)
        .unwrap()
        .u;
    let hat_u_skew1 = skew_unbraced
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == 0x0302)
        .unwrap()
        .u;
    let hat_u_skew2 = skew_braced
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == 0x0302)
        .unwrap()
        .u;
    assert!(
        hat_u_skew1 > hat_u_plain,
        "`\\skew{{10}}\\hat{{x}}` must shift the accent rightward"
    );
    assert_eq!(hat_u_skew1, hat_u_skew2);
    assert!(
        !skew_braced.selection_rects(16..17).is_empty(),
        "`x` inside `\\skew{{10}}{{\\hat}}{{x}}` must retain its exact source offset `16..17`"
    );

    let cap_hat = compile_math(r"\Hat{\Hat{x}}", MathMode::Inline);
    assert!(
        cap_hat.issues().is_empty(),
        "issues: {:?}",
        cap_hat.issues()
    );

    // 8. Argument source-offset preservation on `\unit{m}` / `\units{kg}` and `\ArrowBetweenLines[\downarrow]`.
    let stub = formula_core::StubFont::default();
    let unit_snap = formula_core::compile_with_font(r"\unit{m}", MathMode::Inline, &stub);
    let unit_m_cmd = unit_snap.emit_tape().as_slice()[0];
    assert_eq!(
        (unit_m_cmd.src_start, unit_m_cmd.src_end),
        (6, 7),
        "`\\unit{{m}}` must emit `'m'` with source span `6..7`"
    );
    assert!(!unit_snap.selection_rects(6..7).is_empty());

    let abl_src = r"\ArrowBetweenLines[\downarrow]";
    let abl_snap = compile_math(abl_src, MathMode::Disp);
    assert!(abl_snap.issues().is_empty());
    let abl_cmd = abl_snap.emit_tape().as_slice()[0];
    assert_eq!(
        (abl_cmd.src_start, abl_cmd.src_end),
        (19, 29),
        "`\\ArrowBetweenLines[\\downarrow]` must retain `\\downarrow`'s source span `19..29`"
    );
    assert!(!abl_snap.selection_rects(19..29).is_empty());

    // 9. Discrete wide accents (`\widehat`, `\widetilde`) select the largest variant `<= base_width`
    //    without overhanging, whereas extensible arrows (`\xrightarrow`) retain `>= target_width`;
    //    plus `\colon`, `\pmb`, and `\MoveEqLeft` inside `align`.
    struct DiscreteWideFont {
        consts: formula_core::MathConstants,
    }
    impl formula_core::MathFont for DiscreteWideFont {
        fn glyph(&self, ch: char) -> Option<formula_core::GlyphMetrics> {
            formula_core::StubFont::default().glyph(ch)
        }
        fn constants(&self) -> &formula_core::MathConstants {
            &self.consts
        }
        fn horizontal_variants(&self, ch: char) -> Vec<formula_core::GlyphMetrics> {
            if matches!(ch, '\u{0302}' | '\u{0303}' | '\u{2192}') {
                let mk = |gid: u16, w: f32| formula_core::GlyphMetrics {
                    glyph_id: gid,
                    advance: w,
                    ascent: 0.30,
                    descent: 0.0,
                    italic_correction: 0.0,
                    ink_left: 0.0,
                    ink_right: w,
                    ink_bottom: 0.0,
                    ink_top: 0.30,
                    top_accent: None,
                };
                vec![mk(9001, 0.60), mk(9002, 1.40)]
            } else {
                Vec::new()
            }
        }
    }
    let dw_font = DiscreteWideFont {
        consts: formula_core::MathConstants::default(),
    };
    // Base `ab` in StubFont is `0.5em + 0.5em = 1.0em` wide!
    let wh_snap = formula_core::compile_with_font(r"\widehat{ab}", MathMode::Inline, &dw_font);
    let wh_cmd = wh_snap
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == 0x0302)
        .copied()
        .unwrap();
    let xarr_snap = formula_core::compile_with_font(r"\xrightarrow{a}", MathMode::Inline, &dw_font);
    let xarr_cmd = xarr_snap
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.codepoint == 0x2192)
        .copied()
        .unwrap();
    assert!(
        wh_cmd.slot != xarr_cmd.slot && wh_cmd.u > 0,
        "`\\widehat{{ab}}` (1.0em base) must pick the non-overshooting 0.6em variant centered inside 1.0em, while `\\xrightarrow` picks the >= 1.0em (1.4em) variant"
    );

    let colon_fn = compile_math(r"f\colon X", MathMode::Disp);
    let rel_colon = compile_math(r"f:X", MathMode::Disp);
    assert_ne!(colon_fn.bounds().width, rel_colon.bounds().width);

    let pmb_src = r"\pmb{\infty}";
    let pmb_snap = compile_math(pmb_src, MathMode::Inline);
    assert_eq!(
        pmb_snap
            .emit_tape()
            .as_slice()
            .iter()
            .filter(|c| c.op == FlatOp::DrawChar)
            .count(),
        3,
        "`\\pmb{{\\infty}}` must draw the two AMS overlapped copies plus the real glyph"
    );
    assert!(!pmb_snap.selection_rects(5..11).is_empty());

    let mel_src = r"\begin{align}\MoveEqLeft f(x)\\ &= w\end{align}";
    let mel_snap = compile_math(mel_src, MathMode::Disp);
    assert!(
        mel_snap.issues().is_empty(),
        "issues: {:?}",
        mel_snap.issues()
    );
    let mel_tape = mel_snap.emit_tape();
    let f_u = mel_tape
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('f') || c.codepoint == 0x1D453)
        .unwrap()
        .u;
    let eq_u = mel_tape
        .as_slice()
        .iter()
        .find(|c| c.codepoint == u32::from('='))
        .unwrap()
        .u;
    assert!(
        f_u < eq_u,
        "`\\MoveEqLeft f(x)` in `align` must pull `f(x)` to the left of the `=` alignment point (`f_u={f_u}`, `eq_u={eq_u}`)"
    );
    let f_pos = mel_src.find("f(x)").unwrap();
    assert!(!mel_snap.selection_rects(f_pos..f_pos + 1).is_empty());

    // 10. Shared local macro scope across `\Braket` / `\Set` / `\set` separators (restoring outer env),
    //     nucleus advance/origin preservation on `\cancel` / `\bcancel` / `\xcancel` / `\cancelto`
    //     vs `\enclose`, side-specific `\enclose{top}`, and field-by-field `\toggle`!
    let bk_def = compile_math(r"\def\a{w}\Braket{\def\a{x}a|\a}\a", MathMode::Disp);
    assert!(bk_def.issues().is_empty(), "issues: {:?}", bk_def.issues());
    let bk_cps: Vec<u32> = bk_def
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| c.codepoint)
        .collect();
    // `[ '⟨', 'a', '|', 'x', '⟩', 'w' ]`
    assert_eq!(bk_cps.len(), 6, "cps: {bk_cps:?}");
    assert!(
        matches!(bk_cps[3], 0x78 | 0x1D465),
        "second segment of `\\Braket` must see `\\def\\a{{x}}` from first segment"
    );
    assert!(
        matches!(bk_cps[5], 0x77 | 0x1D464),
        "outer `\\a` after `\\Braket` must restore to `'w'`"
    );

    let set_def = compile_math(r"\Set{\def\a{x}a|\a} + \set{\def\b{z}b|\b}", MathMode::Disp);
    assert!(
        set_def.issues().is_empty(),
        "issues: {:?}",
        set_def.issues()
    );

    let bk_braced_local = compile_math(r"\Braket{{\def\a{x}a}|\a}", MathMode::Disp);
    assert!(
        bk_braced_local
            .issues()
            .iter()
            .any(|i| i.code == "undefined-cs"),
        "nested braced `{{\\def\\a{{x}}a}}` inside `\\Braket` must not leak across `|`"
    );

    let x_plain = formula_core::compile_with_font("x", MathMode::Inline, &stub);
    let can_x = formula_core::compile_with_font(r"\cancel{x}", MathMode::Inline, &stub);
    let bcan_x = formula_core::compile_with_font(r"\bcancel{x}", MathMode::Inline, &stub);
    let xcan_x = formula_core::compile_with_font(r"\xcancel{x}", MathMode::Inline, &stub);
    let canto_x = formula_core::compile_with_font(r"\cancelto{0}{x}", MathMode::Inline, &stub);
    assert_eq!(x_plain.bounds().width, 34_734);
    assert_eq!(can_x.bounds().width, x_plain.bounds().width);
    assert_eq!(bcan_x.bounds().width, x_plain.bounds().width);
    assert_eq!(xcan_x.bounds().width, x_plain.bounds().width);
    assert_eq!(canto_x.bounds().width, x_plain.bounds().width);
    let can_x_char = can_x
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| c.op == FlatOp::DrawChar)
        .unwrap()
        .u;
    let canto_x_char = canto_x
        .emit_tape()
        .as_slice()
        .iter()
        .find(|c| {
            c.op == FlatOp::DrawChar && (c.codepoint == u32::from('x') || c.codepoint == 0x1D465)
        })
        .unwrap()
        .u;
    assert_eq!(
        can_x_char, 0,
        "`\\cancel{{x}}` must keep nucleus `'x'` at u = 0"
    );
    assert_eq!(
        canto_x_char, 0,
        "`\\cancelto{{0}}{{x}}` must keep nucleus `'x'` at u = 0"
    );

    let enc_diag =
        formula_core::compile_with_font(r"\enclose{updiagonalstrike}{x}", MathMode::Inline, &stub);
    assert!(
        enc_diag.bounds().width > x_plain.bounds().width,
        "`\\enclose{{updiagonalstrike}}{{x}}` retains enclosure padding"
    );
    let enc_top = formula_core::compile_with_font(r"\enclose{top}{x}", MathMode::Inline, &stub);
    assert_eq!(
        enc_top.bounds().width,
        x_plain.bounds().width,
        "`\\enclose{{top}}{{x}}` pads only top without widening horizontal advance"
    );

    let tog = compile_math(
        r"\toggle {\toggle {a} {b} \endtoggle} {c} \endtoggle",
        MathMode::Inline,
    );
    assert!(tog.issues().is_empty(), "issues: {:?}", tog.issues());
    assert_eq!(tog.emit_tape().as_slice().len(), 1);

    // 76. Width-constrained `\parbox`, `\\` / `\newline` forced breaks, `p/m/b/w` array columns,
    //     and `\vbox{\hsize=...}` line wrapping:
    let pb_wrap = formula_core::compile_with_font(r"\parbox{1em}{ab cd}", MathMode::Inline, &stub);
    assert!(
        pb_wrap.issues().is_empty(),
        "issues: {:?}",
        pb_wrap.issues()
    );
    assert_eq!(pb_wrap.bounds().width, ONE_EM);
    let pb_chars: Vec<_> = pb_wrap
        .emit_tape()
        .as_slice()
        .iter()
        .copied()
        .filter(|c| c.op == FlatOp::DrawChar)
        .collect();
    assert_eq!(pb_chars.len(), 4, "pb_chars: {pb_chars:?}");
    for ch_cmd in &pb_chars {
        assert!(
            ch_cmd.u >= 0 && ch_cmd.u + ch_cmd.width <= ONE_EM,
            "parbox glyph {:?} overflowed 1em width: u={}, w={}",
            char::from_u32(ch_cmd.codepoint),
            ch_cmd.u,
            ch_cmd.width
        );
    }
    assert_eq!(pb_chars[0].v, pb_chars[1].v, "`a` and `b` share line 1");
    assert_eq!(pb_chars[2].v, pb_chars[3].v, "`c` and `d` share line 2");
    assert!(
        pb_chars[0].v > pb_chars[2].v,
        "line 1 (`ab`) must sit above line 2 (`cd`): v1={}, v2={}",
        pb_chars[0].v,
        pb_chars[2].v
    );
    assert_eq!(pb_chars[0].u, 0);
    assert_eq!(
        pb_chars[2].u, 0,
        "line 2 (`cd`) starts flush left after discarded space"
    );

    let pb_top =
        formula_core::compile_with_font(r"\parbox[t]{1em}{ab\\cd}", MathMode::Inline, &stub);
    let pb_bot =
        formula_core::compile_with_font(r"\parbox[b]{1em}{ab\\cd}", MathMode::Inline, &stub);
    let pb_nl =
        formula_core::compile_with_font(r"\parbox{2em}{ab\newline cd}", MathMode::Inline, &stub);
    for snap in [&pb_top, &pb_bot, &pb_nl] {
        assert!(snap.issues().is_empty(), "issues: {:?}", snap.issues());
        let cps: Vec<u32> = snap
            .emit_tape()
            .as_slice()
            .iter()
            .filter(|c| c.op == FlatOp::DrawChar)
            .map(|c| c.codepoint)
            .collect();
        assert_eq!(
            cps,
            vec![
                u32::from('a'),
                u32::from('b'),
                u32::from('c'),
                u32::from('d')
            ],
            "`\\\\` and `\\newline` must start a new line without emitting backslash glyphs"
        );
    }
    let top_chars: Vec<_> = pb_top
        .emit_tape()
        .as_slice()
        .iter()
        .copied()
        .filter(|c| c.op == FlatOp::DrawChar)
        .collect();
    let bot_chars: Vec<_> = pb_bot
        .emit_tape()
        .as_slice()
        .iter()
        .copied()
        .filter(|c| c.op == FlatOp::DrawChar)
        .collect();
    assert_eq!(
        top_chars[0].v, 0,
        "`\\parbox[t]` anchors first baseline at v = 0"
    );
    assert_eq!(
        bot_chars[2].v, 0,
        "`\\parbox[b]` anchors last baseline at v = 0"
    );

    let arr_par = formula_core::compile_with_font(
        r"\begin{array}{p{1em}w{r}{2em}} ab cd & x \\ \end{array}",
        MathMode::Disp,
        &stub,
    );
    assert!(
        arr_par.issues().is_empty(),
        "issues: {:?}",
        arr_par.issues()
    );
    let arr_chars: Vec<_> = arr_par
        .emit_tape()
        .as_slice()
        .iter()
        .copied()
        .filter(|c| c.op == FlatOp::DrawChar)
        .collect();
    assert_eq!(arr_chars.len(), 5, "arr_chars: {arr_chars:?}");
    assert!(
        arr_chars[0].v > arr_chars[2].v,
        "`p{{1em}}` array column must wrap `ab cd` onto two lines"
    );

    let vb_hsize =
        formula_core::compile_with_font(r"\vbox{\hsize=1.5em a + b}", MathMode::Inline, &stub);
    assert!(
        vb_hsize.issues().is_empty(),
        "issues: {:?}",
        vb_hsize.issues()
    );
    assert_eq!(vb_hsize.bounds().width, ONE_EM + ONE_EM / 2);
    let vb_chars: Vec<_> = vb_hsize
        .emit_tape()
        .as_slice()
        .iter()
        .copied()
        .filter(|c| c.op == FlatOp::DrawChar)
        .collect();
    assert_eq!(vb_chars.len(), 3);
    assert_eq!(vb_chars[0].v, vb_chars[1].v, "`a +` stays on line 1");
    assert!(
        vb_chars[1].u > vb_chars[0].u + vb_chars[0].width,
        "`+` at line break retains binary operator spacing before `+`"
    );
    assert!(vb_chars[0].v > vb_chars[2].v, "`b` wraps onto line 2");

    // 77. Radix-specific `\char` scanning and strict `\U` / `\unicode` validation:
    let ch_dec = compile_math(r"\text{\char65abc}", MathMode::Inline);
    assert!(ch_dec.issues().is_empty(), "issues: {:?}", ch_dec.issues());
    let ch_dec_cps: Vec<u32> = ch_dec
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| c.codepoint)
        .collect();
    assert_eq!(
        ch_dec_cps,
        vec![
            u32::from('A'),
            u32::from('a'),
            u32::from('b'),
            u32::from('c')
        ],
        "`\\char65abc` must consume decimal `65` only and leave `abc` intact"
    );

    let ch_hex = compile_math(r#"{\text{\char"41xyz}}"#, MathMode::Inline);
    assert!(ch_hex.issues().is_empty(), "issues: {:?}", ch_hex.issues());
    let ch_hex_cps: Vec<u32> = ch_hex
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| c.codepoint)
        .collect();
    assert_eq!(
        ch_hex_cps,
        vec![
            u32::from('A'),
            u32::from('x'),
            u32::from('y'),
            u32::from('z')
        ],
        "`\\char\"41xyz` must consume uppercase hex `41` only and leave `xyz` intact"
    );

    let ch_oct = compile_math(r"\text{\char'101z}", MathMode::Inline);
    assert!(ch_oct.issues().is_empty(), "issues: {:?}", ch_oct.issues());
    let ch_oct_cps: Vec<u32> = ch_oct
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| c.codepoint)
        .collect();
    assert_eq!(
        ch_oct_cps,
        vec![u32::from('A'), u32::from('z')],
        "`\\char'101z` must recognize PrimeMark apostrophe as octal prefix"
    );

    let ch_alpha = compile_math(r"\text{\char`A\char`\3}", MathMode::Inline);
    assert!(
        ch_alpha.issues().is_empty(),
        "issues: {:?}",
        ch_alpha.issues()
    );
    let ch_alpha_cps: Vec<u32> = ch_alpha
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| c.codepoint)
        .collect();
    assert_eq!(ch_alpha_cps, vec![u32::from('A'), u32::from('3')]);

    let ch_bad_alpha = compile_math(r"\char`\nix", MathMode::Inline);
    assert!(
        ch_bad_alpha.issues().iter().any(|i| i.code == "bad-alpha"),
        "expected `bad-alpha` for `\\char`\\nix`, got {:?}",
        ch_bad_alpha.issues()
    );
    let ch_missing = compile_math(r"\char {40}", MathMode::Inline);
    assert!(
        ch_missing.issues().iter().any(|i| i.code == "missing-num"),
        "expected `missing-num` for `\\char {{40}}`, got {:?}",
        ch_missing.issues()
    );

    let uni_ok = compile_math(
        r"\unicode[.55,0.05][Garamond]{x41}\unicode[Garamond]{65}[x]\U{0041}",
        MathMode::Inline,
    );
    assert!(uni_ok.issues().is_empty(), "issues: {:?}", uni_ok.issues());
    let uni_cps: Vec<u32> = uni_ok
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| c.codepoint)
        .collect();
    // `'A'`, `'A'`, `'['`, `'x'` (`0x1D465`), `']'`, `'A'` (`0x1D434`)
    assert_eq!(uni_cps.len(), 6, "uni_cps: {uni_cps:?}");

    let uni_bad_font = compile_math(r"\unicode[arial;]{8922}", MathMode::Inline);
    assert!(uni_bad_font.issues().iter().any(|i| i.code == "bad-font"));
    let uni_bad_num = compile_math(r"\unicode{4A}", MathMode::Inline);
    assert!(uni_bad_num.issues().iter().any(|i| i.code == "bad-unicode"));
    let raw_u_bad = compile_math(r"\U{892G}", MathMode::Inline);
    assert!(raw_u_bad.issues().iter().any(|i| i.code == "bad-unicode"));

    // 78. `SemanticCache` & `sep_memo` cumulative `ScopeCost` accounting (`expanded_tokens`,
    //     `expanded_bytes`, `expansions`, `work_steps`) — warm `Session` vs cold `compile_math`:
    let def_a = format!("\\def\\a{{{}}}", "x".repeat(8_000));
    let init_tok_tail = format!("{def_a}{{\\a}}");
    let mut sess_tail = Session::with_text(&init_tok_tail, SessionOpts::default());
    assert!(sess_tail.snapshot().issues().is_empty());
    let ins_32_a = "\\a ".repeat(32);
    let snap_tail = sess_tail
        .edit(Edit {
            delete: def_a.len()..def_a.len(),
            insert: &ins_32_a,
        })
        .clone();
    let cold_tail = compile_math(sess_tail.source(), MathMode::Disp);
    assert!(
        cold_tail.issues().iter().any(|i| i.code == "macro-buffer"),
        "expected cold `macro-buffer`, got {:?}",
        cold_tail.issues()
    );
    assert_eq!(snap_tail.issues(), cold_tail.issues());
    assert_eq!(
        snap_tail.emit_tape().as_slice(),
        cold_tail.emit_tape().as_slice(),
        "warm session with trailing cached `{{\\a}}` must match cold compile at token limit"
    );

    // Reverse order: cached `{\a}` BEFORE 32 inserted `\a`s must charge its 8,000 tokens on cache hit!
    let mut sess_head = Session::with_text(&init_tok_tail, SessionOpts::default());
    let end_off = init_tok_tail.len();
    let snap_head = sess_head
        .edit(Edit {
            delete: end_off..end_off,
            insert: &ins_32_a,
        })
        .clone();
    let cold_head = compile_math(sess_head.source(), MathMode::Disp);
    assert!(cold_head.issues().iter().any(|i| i.code == "macro-buffer"));
    assert_eq!(snap_head.issues(), cold_head.issues());
    assert_eq!(
        snap_head.emit_tape().as_slice(),
        cold_head.emit_tape().as_slice(),
        "warm session reusing leading `{{\\a}}` must charge expanded_tokens so trailing `\\a` hits macro-buffer"
    );

    // Pure `expanded_bytes` limit (`7_800 * "\\textstyle"` = 7,800 tokens, 78,000 bytes -> 27 calls = 210,600 tokens < 262,144, 2,106,000 bytes > 2,097,152):
    let def_b = format!("\\def\\b{{{}}}", "\\textstyle".repeat(7_800));
    let init_bytes = format!("{def_b}{{\\b}}");
    let mut sess_bytes = Session::with_text(&init_bytes, SessionOpts::default());
    assert!(sess_bytes.snapshot().issues().is_empty());
    let ins_26_b = "\\b ".repeat(26);
    let snap_bytes = sess_bytes
        .edit(Edit {
            delete: init_bytes.len()..init_bytes.len(),
            insert: &ins_26_b,
        })
        .clone();
    let cold_bytes = compile_math(sess_bytes.source(), MathMode::Disp);
    assert!(
        cold_bytes.issues().iter().any(|i| i.code == "macro-buffer"),
        "expected cold `macro-buffer` on expanded_bytes limit, got {:?}",
        cold_bytes.issues()
    );
    assert_eq!(snap_bytes.issues(), cold_bytes.issues());
    assert_eq!(
        snap_bytes.emit_tape().as_slice(),
        cold_bytes.emit_tape().as_slice(),
        "warm session reusing `{{\\b}}` must charge expanded_bytes identically to cold compile"
    );

    // `sep_memo` in `array` `*{27}{c @{\b}}` must also enforce `expanded_bytes`:
    let sep_overflow = compile_math(
        &format!("{def_b}\\begin{{array}}{{*{{27}}{{c @{{\\b}}}}}} x \\end{{array}}"),
        MathMode::Disp,
    );
    assert!(
        sep_overflow
            .issues()
            .iter()
            .any(|i| i.code == "macro-buffer"),
        "expected `sep_memo` in `array` preamble to enforce `expanded_bytes`, got {:?}",
        sep_overflow.issues()
    );

    // 79. Natural-width `\vbox` baseline preservation & O(N) math paragraph line-breaking:
    let g_plain = formula_core::compile_with_font("g", MathMode::Inline, &stub);
    let g_vbox = formula_core::compile_with_font(r"\vbox{g}", MathMode::Inline, &stub);
    let g_vtop = formula_core::compile_with_font(r"\vtop{g}", MathMode::Inline, &stub);
    let g_vbox_hsize =
        formula_core::compile_with_font(r"\vbox{\hsize=10em g}", MathMode::Inline, &stub);
    assert_eq!(g_vbox.bounds().ascent, g_plain.bounds().ascent);
    assert_eq!(g_vbox.bounds().descent, g_plain.bounds().descent);
    assert_eq!(g_vtop.bounds().descent, g_plain.bounds().descent);
    assert_eq!(g_vbox_hsize.bounds().descent, g_plain.bounds().descent);
    assert_eq!(
        g_vbox.emit_tape().as_slice()[0].v,
        0,
        "natural-width `\\vbox{{g}}` must preserve baseline v = 0"
    );
    let frac_plain = formula_core::compile_with_font(r"\frac{a}{b}", MathMode::Disp, &stub);
    let frac_vbox = formula_core::compile_with_font(r"\vbox{\frac{a}{b}}", MathMode::Disp, &stub);
    assert_eq!(frac_vbox.bounds(), frac_plain.bounds());

    let unbreakable_2k = format!(r"\vbox{{\hsize=1em {}}}", "a".repeat(2_000));
    let snap_2k = formula_core::compile_with_font(&unbreakable_2k, MathMode::Inline, &stub);
    assert_eq!(snap_2k.emit_tape().as_slice().len(), 2_000);

    let breakable_1k = format!(r"\vbox{{\hsize=2em {}a}}", "a+".repeat(999));
    let snap_brk = formula_core::compile_with_font(&breakable_1k, MathMode::Inline, &stub);
    assert_eq!(snap_brk.emit_tape().as_slice().len(), 1_999);
}

#[test]
fn deep_nesting_700_and_max_depth_on_small_stack() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            // 1. 700-deep `{...}` braces: succeeds with zero issues, edits incrementally, and drops cleanly!
            let braces_700 = format!("{}x{}", "{".repeat(700), "}".repeat(700));
            let mut sess = Session::with_text(&braces_700, SessionOpts::default());
            assert!(
                sess.snapshot().issues().is_empty(),
                "700-deep braces should succeed without issues: {:?}",
                sess.snapshot().issues()
            );
            assert_eq!(sess.snapshot().emit_tape().count(), 1);
            // Structural equality & incremental edit inside 700-deep braces:
            sess.edit(Edit {
                delete: 700..701,
                insert: "a+b",
            });
            assert!(sess.snapshot().issues().is_empty());
            let cold_braces = compile_math(sess.source(), MathMode::Disp);
            assert_eq!(sess.snapshot(), &cold_braces);
            drop((sess, cold_braces));

            // 2. 700-deep `\cfrac` and `\sqrt` nesting on a 2 MiB thread stack:
            let cfrac_700 = format!("{}x{}", r"\cfrac{1}{".repeat(700), "}".repeat(700));
            let cfrac_snap = compile_math(&cfrac_700, MathMode::Disp);
            assert!(
                cfrac_snap.issues().is_empty(),
                "700-deep cfrac issues: {:?}",
                cfrac_snap.issues()
            );
            assert!(cfrac_snap.emit_tape().count() > 700);
            drop(cfrac_snap);

            let sqrt_700 = format!("{}x{}", r"\sqrt{".repeat(700), "}".repeat(700));
            let sqrt_snap = compile_math(&sqrt_700, MathMode::Disp);
            assert!(
                sqrt_snap.issues().is_empty(),
                "700-deep sqrt issues: {:?}",
                sqrt_snap.issues()
            );
            drop(sqrt_snap);

            // 3. 805-deep `{...}` exceeds MAX_NESTING (800) cleanly with `max-depth` issue:
            let braces_805 = format!("{}x{}", "{".repeat(805), "}".repeat(805));
            let over_snap = compile_math(&braces_805, MathMode::Disp);
            assert!(
                over_snap.issues().iter().any(|i| i.code == "max-depth"),
                "expected `max-depth` on 805-deep braces, got {:?}",
                over_snap.issues()
            );
            drop(over_snap);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn session_escalates_bare_verb_at_scope_boundaries() {
    // Inserting bare `\verb` right before a scope's closing delimiter must escalate out of
    // the inner scope so `\verb` consumes the delimiter identically to cold `compile_math`.
    let cases = [
        ("{}a}b}", 1..1, r"\verb"),
        ("{}a}b}", 1..1, r"\verb*"),
        ("{}*", 1..1, r"\verb*|a|"),
        (r"\begingroup\endgroup+x\endgroup", 11..11, r"\verb"),
        (r"\begin{matrix} & a \end{matrix}", 15..15, r"\verb"),
    ];

    for (initial, delete, insert) in cases {
        let mut sess = Session::with_text(initial, SessionOpts::default());
        sess.edit(Edit { delete, insert });
        let src = sess.source();
        let inc = sess.snapshot();
        let cold = compile_math(src, MathMode::Disp);
        assert_eq!(
            inc, &cold,
            "incremental vs cold mismatch for source {src:?}"
        );
        assert_eq!(
            inc.issues(),
            cold.issues(),
            "issues mismatch for source {src:?}"
        );
    }
}

#[test]
fn physics_grid_generators_expand_into_enclosing_grid_in_session() {
    for (generated, explicit) in [
        (r"\mqty{\imat{2}\\x&y}", r"\mqty{1&0\\0&1\\x&y}"),
        (r"\smqty{\imat{3}}", r"\smqty{1&0&0\\0&1&0\\0&0&1}"),
        (
            r"\begin{pmatrix}\pmat{1}\\b&c\end{pmatrix}",
            r"\begin{pmatrix}0&1\\1&0\\b&c\end{pmatrix}",
        ),
    ] {
        let g = compile_math(generated, MathMode::Disp);
        let e = compile_math(explicit, MathMode::Disp);
        assert_eq!(
            g.bounds(),
            e.bounds(),
            "session metrics mismatch for {generated} vs {explicit}"
        );
    }
}

#[test]
fn html_and_action_wrapper_commands_preserve_descendant_source_spans() {
    let cases = [
        (r"\class{foo}{xy}", 12u32, 13u32),
        (r"\cssId{myid}{xy}", 13, 14),
        (r"\href{https://example.com}{xy}", 27, 28),
        (r"\data{k=v}{xy}", 11, 12),
        (r"\style{color:red}{xy}", 18, 19),
        (r"\mathtip{xy}{tip}", 9, 10),
        (r"\texttip{xy}{a tip}", 9, 10),
    ];

    for (src, x_off, y_off) in cases {
        let snap = compile_math(src, MathMode::Inline);
        let chars: Vec<_> = snap
            .emit_tape()
            .as_slice()
            .iter()
            .copied()
            .filter(|c| c.op == FlatOp::DrawChar)
            .collect();
        assert_eq!(chars.len(), 2, "expected 2 glyphs for {src}, got {chars:?}");
        assert_eq!(
            (chars[0].src_start, chars[0].src_end),
            (x_off, x_off + 1),
            "x span mismatch in {src}"
        );
        assert_eq!(
            (chars[1].src_start, chars[1].src_end),
            (y_off, y_off + 1),
            "y span mismatch in {src}"
        );

        let hit_x = snap.hit_test(
            chars[0].u + chars[0].width / 4,
            chars[0].v + chars[0].ascent / 2,
        );
        let hit_y = snap.hit_test(
            chars[1].u + chars[1].width / 4,
            chars[1].v + chars[1].ascent / 2,
        );
        assert_eq!(
            (hit_x.src_start, hit_x.src_len),
            (x_off, 1),
            "hit_test x in {src}"
        );
        assert_eq!(
            (hit_y.src_start, hit_y.src_len),
            (y_off, 1),
            "hit_test y in {src}"
        );

        let rx = snap.selection_rects((x_off as usize)..(x_off as usize + 1));
        let ry = snap.selection_rects((y_off as usize)..(y_off as usize + 1));
        assert_eq!(rx.len(), 1, "selection_rects x in {src}");
        assert_eq!(ry.len(), 1, "selection_rects y in {src}");
        assert_eq!(rx[0].u, chars[0].u, "selection x u in {src}");
        assert_eq!(ry[0].u, chars[1].u, "selection y u in {src}");
        assert!(
            rx[0].u + rx[0].width <= ry[0].u,
            "non-overlapping x/y rects in {src}"
        );

        let mut sess = Session::with_text(src, SessionOpts::default());
        sess.edit(Edit {
            delete: (y_off as usize)..(y_off as usize + 1),
            insert: "z",
        });
        let cold = compile_math(sess.source(), MathMode::Disp);
        assert_eq!(
            sess.snapshot(),
            &cold,
            "incremental mismatch after edit in {src}"
        );
    }

    // Scripted and single-char `\mathop` wrappers also preserve exact character spans.
    let scripted = compile_math(r"\class{foo}{x_i}^2", MathMode::Inline);
    let sc_spans: Vec<(u32, u32)> = scripted
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| (c.src_start, c.src_end))
        .collect();
    assert_eq!(sc_spans, vec![(12, 13), (17, 18), (14, 15)]);

    let mathop = compile_math(r"\mathop{\class{foo}{g}}_i^n", MathMode::Disp);
    let op_spans: Vec<(u32, u32)> = mathop
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| (c.src_start, c.src_end))
        .collect();
    assert!(
        op_spans.contains(&(20, 21))
            && op_spans.contains(&(24, 25))
            && op_spans.contains(&(26, 27)),
        "expected exact spans for g, i, n in \\mathop{{\\class{{foo}}{{g}}}}_i^n, got {op_spans:?}"
    );
}

#[test]
fn cached_scope_expanded_group_diagnostics_are_shift_invariant() {
    let cases = [
        ("xxxxxx{{t\\begingroup}}", 0..6, ""),
        ("{{t\\begingroup}}", 0..0, "xxxxxx"),
        ("abcdef{\\frac{1}{\\begingroup}}", 0..6, ""),
        ("abcdef{\\text{{x\\begingroup}}}", 0..6, ""),
        ("abcdef{\\def\\bad{{\\begingroup x}}\\bad}", 0..6, ""),
    ];

    for (initial, delete, insert) in cases {
        let mut sess = Session::with_text(initial, SessionOpts::default());
        let cold_initial = compile_math(initial, MathMode::Disp);
        assert_eq!(
            sess.snapshot().issues(),
            cold_initial.issues(),
            "initial issues mismatch for {initial:?}"
        );

        sess.edit(Edit { delete, insert });
        let final_src = sess.source();
        let warm = sess.snapshot();
        let cold = compile_math(final_src, MathMode::Disp);
        assert_eq!(
            warm.issues(),
            cold.issues(),
            "warm vs cold issues mismatch for {final_src:?} (from {initial:?})"
        );
        assert_eq!(
            warm, &cold,
            "warm vs cold snapshot mismatch for {final_src:?} (from {initial:?})"
        );
    }
}

#[test]
fn session_scoped_negative_advances_preserve_geometry_and_reuse() {
    let stub = formula_core::font::StubFont::default();
    let ungrouped = formula_core::compile_with_font(r"a\kern-0.2em b", MathMode::Disp, &stub);
    for src in [
        r"a{\kern-0.2em}b",
        r"a\hbox{\kern-0.2em}b",
        r"a\mathord{\kern-0.2em}b",
        r"a\hphantom{\kern-0.2em}b",
        r"a\rule{-0.2em}{0pt}b",
        r"a\Rule{-0.2em}{0pt}{0pt}b",
        r"a\Space{-0.2em}{0pt}{0pt}b",
    ] {
        let grouped = formula_core::compile_with_font(src, MathMode::Disp, &stub);
        assert_eq!(
            grouped.bounds().width,
            ungrouped.bounds().width,
            "scoped negative advance mismatch for {src}"
        );
    }

    let neg = formula_core::compile_with_font(r"{\kern-0.2em}", MathMode::Disp, &stub);
    assert!(
        neg.bounds().width < 0,
        "expected negative Bounds::width for {{\\kern-0.2em}}, got {}",
        neg.bounds().width
    );

    let mut sess = Session::with_text(r"x + a{\kern-0.2em}b", SessionOpts::default());
    sess.edit(Edit {
        delete: 0..1,
        insert: "z",
    });
    let warm = sess.snapshot();
    let cold = compile_math(sess.source(), MathMode::Disp);
    assert_eq!(warm, &cold);
}

#[test]
fn session_macro_expanded_vbox_hsize_and_group_scoping() {
    let stub = formula_core::font::StubFont::default();
    let direct = formula_core::compile_with_font(r"\vtop{\hsize=2em a+b}", MathMode::Disp, &stub);
    let expanded =
        formula_core::compile_with_font(r"\def\A{\vtop{\hsize=2em a+b}}\A", MathMode::Disp, &stub);
    assert_eq!(expanded.bounds(), direct.bounds());

    let nat = formula_core::compile_with_font(r"\vtop{a+b}", MathMode::Disp, &stub);
    let no_leak =
        formula_core::compile_with_font(r"\def\A{{\hsize=5em}}\A\vtop{a+b}", MathMode::Disp, &stub);
    assert_eq!(no_leak.bounds(), nat.bounds());

    let no_leak_sz = formula_core::compile_with_font(
        r"\def\A{{\Huge x}}\A\hsize=1em\vtop{a}",
        MathMode::Disp,
        &stub,
    );
    let direct_sz =
        formula_core::compile_with_font(r"{\Huge x}\hsize=1em\vtop{a}", MathMode::Disp, &stub);
    assert_eq!(no_leak_sz.bounds(), direct_sz.bounds());

    let sf = formula_core::compile_with_font(r"\splitfrac{a}{+b}", MathMode::Disp, &stub);
    let sf_exp = formula_core::compile_with_font(r"\splitfrac{a}{{}+b}", MathMode::Disp, &stub);
    assert_eq!(sf.bounds().width, sf_exp.bounds().width);
    let spans: Vec<(u32, u32)> = sf
        .emit_tape()
        .as_slice()
        .iter()
        .filter(|c| c.op == FlatOp::DrawChar)
        .map(|c| (c.src_start, c.src_end))
        .collect();
    assert_eq!(spans, vec![(11, 12), (14, 15), (15, 16)]);
}
