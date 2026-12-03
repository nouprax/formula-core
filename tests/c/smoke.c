#include <stdio.h>
#include "formula_core.h"

int main(void) {
    FcFormula *f = NULL;
    FcRenderOptions display = {.style = FC_STYLE_DISPLAY, .overflow = FC_OVERFLOW_LINEBREAK};
    if (fc_render_latex("x^2 + \\frac{a}{b}", &display, &f) != FC_STATUS_OK) {
        fprintf(stderr, "error: %s\n", fc_last_error_message());
        return 1;
    }
    FcMetrics m = fc_formula_metrics(f);
    FcBounds b = fc_formula_bounds(f);
    size_t n = 0;
    const FcFlatCmd *tape = fc_formula_tape(f, &n);
    printf("ir v%u: width=%.3f ink=[%.3f, %.3f] ascent=%.3f descent=%.3f cmds=%zu width_em=%d\n", fc_ir_version(),
           m.width, m.ink_left, m.ink_right, m.ascent, m.descent, n, b.width);
    if (m.ink_left > 0.0f || m.ink_right < m.width || tape == NULL || n == 0) {
        return 1;
    }
    for (size_t i = 0; i < n; i++) {
        const FcFlatCmd *it = &tape[i];
        if (it->op == FC_FLAT_OP_DRAW_CHAR) {
            printf("  char U+%04X shape=%u at (%d, %d) scale %d\n", it->codepoint, it->shape_id, it->u, it->v,
                   it->scale);
        } else {
            printf("  op=%u at (%d, %d) w=%d asc=%d desc=%d\n", it->op, it->u, it->v, it->width, it->ascent,
                   it->descent);
        }
    }
    fc_formula_free(f);

    /* Diagonal cancellation & contour steps. */
    if (fc_render_latex("\\cancel{x}", NULL, &f) != FC_STATUS_OK) {
        return 1;
    }
    tape = fc_formula_tape(f, &n);
    if (n < 2) {
        return 1;
    }
    fc_formula_free(f);

    /* Colors: an item without one inherits the host's foreground color. */
    if (fc_render_latex("a \\textcolor{red}{b}", NULL, &f) != FC_STATUS_OK) {
        return 1;
    }
    tape = fc_formula_tape(f, &n);
    size_t colored_count = 0;
    for (size_t i = 0; i < n; i++) {
        if (tape[i].paint_kind != 0) {
            colored_count++;
        }
    }
    if (colored_count == 0) {
        return 1;
    }
    fc_formula_free(f);

    /* Deduplicated shape outlines & FCTP binary buffer. */
    if (fc_render_latex("\\frac{ab}{\\cancel{c}}", NULL, &f) != FC_STATUS_OK) {
        return 1;
    }
    size_t tape_bytes_len = 0;
    const uint8_t *tape_bytes = fc_formula_tape_bytes(f, &tape_bytes_len);
    if (tape_bytes_len < 28 || tape_bytes[0] != 'F' || tape_bytes[1] != 'C') {
        return 1;
    }
    FcShapeOutlines *outlines = fc_shape_outlines(f);
    size_t outline_count = fc_shape_outlines_count(outlines);
    if (outline_count == 0) {
        return 1;
    }
    uint16_t sid = 0;
    FcFill fill;
    if (!fc_shape_outlines_get(outlines, 0, &sid, &fill) || fill.verb_count == 0) {
        return 1;
    }
    printf("outlines=%zu alt=%s\n", outline_count, fc_formula_alt_text(f));
    fc_shape_outlines_free(outlines);
    fc_formula_free(f);

    printf("font axis height: %.3f em\n", fc_bundled_font_metrics().axis_height);
    size_t font_len = 0;
    const uint8_t *font = fc_bundled_font_data(&font_len);
    printf("bundled font: %zu bytes, tag %.4s\n", font_len, (const char *)font);

    FcSegments *segs = NULL;
    if (fc_render_latex_segments("a + b = c", NULL, &segs) != FC_STATUS_OK) {
        return 1;
    }
    printf("segments:");
    for (size_t i = 0; i < fc_segments_count(segs); i++) {
        printf(" [width %.3f, penalty %d, glue %.3f]", fc_formula_metrics(fc_segments_formula(segs, i)).width,
               fc_segments_penalty(segs, i), fc_segments_glue_after(segs, i));
    }
    printf("\n");
    fc_segments_free(segs);

    /* Equation numbers across a document; the \eqref comes first. */
    FcRenderOptions numbered = {.style = FC_STYLE_DISPLAY, .max_width = 20.0f, .tags = FC_TAG_MODE_AMS};
    const char *doc_src[] = {
        "x = \\eqref{mm}",
        "\\begin{equation} v = \\frac{V[S]}{K + [S]} \\label{mm} \\end{equation}",
    };
    const FcStyle doc_styles[] = {FC_STYLE_TEXT, FC_STYLE_DISPLAY};
    FcDocument *doc = NULL;
    if (fc_render_document(doc_src, doc_styles, 2, &numbered, &doc) != FC_STATUS_OK) {
        return 1;
    }
    for (size_t i = 0; i < fc_document_count(doc); i++) {
        const FcFormula *item = fc_document_formula(doc, i);
        if (item == NULL) {
            return 1;
        }
        FcTag tag;
        FcLink link;
        if (fc_formula_tag(item, 0, &tag)) {
            printf("formula %zu: tag %s (label %s) at x=%.3f\n", i, tag.text, tag.label ? tag.label : "-", tag.x);
        }
        if (fc_formula_link(item, 0, &link)) {
            printf("formula %zu: link to %s, %s\n", i, link.label, link.defined ? "defined" : "undefined");
        }
    }
    fc_document_free(doc);

    if (fc_render_latex("\\nope", NULL, &f) != FC_STATUS_PARSE_ERROR || f != NULL) {
        return 1;
    }
    printf("expected error: %s\n", fc_last_error_message());

    /* noerrors: a formula with an error is shown as its source. */
    const char *noerrors[] = {"noerrors"};
    FcRenderOptions recover = {.packages = noerrors, .package_count = 1};
    if (fc_render_latex_recover("\\nope", &recover, &f) != FC_STATUS_RECOVERED || f == NULL) {
        return 1;
    }
    tape = fc_formula_tape(f, &n);
    printf("recovered: %zu cmds, error: %s\n", n, fc_last_error_message());
    fc_formula_free(f);

    /* Incremental session smoke check. */
    FcSession *sess = fc_session_source("\\frac{a+b}{c+d}", FC_MATH_MODE_DISP);
    if (sess == NULL) {
        return 1;
    }
    size_t cmd_count = 0;
    const FcFlatCmd *cmds = fc_session_tape(sess, &cmd_count);
    if (cmd_count < 5 || cmds == NULL) {
        return 1;
    }
    if (fc_session_edit(sess, 6, 7, "x_1") != FC_STATUS_OK) {
        return 1;
    }
    FcStepStats st = fc_session_stats(sess);
    FcCaretBox caret = fc_session_caret(sess, 6, 1);
    FcHitOutcome hit = fc_session_hit(sess, caret.u + 1024, caret.v_base + 4096);
    printf("session: cmds=%zu hits=%u reused_cst=%u hit_off=%zu\n", cmd_count, st.frame_hits, st.cst_reused,
           hit.utf8_offset);
    fc_session_free(sess);
    return 0;
}
