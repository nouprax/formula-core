#include <stdio.h>
#include "formula_core.h"

int main(void) {
    FcDisplayList *dl = NULL;
    FcRenderOptions display = {.style = FC_STYLE_DISPLAY, .overflow = FC_OVERFLOW_LINEBREAK};
    if (fc_render_latex("x^2 + \\frac{a}{b}", &display, &dl) != FC_STATUS_OK) {
        fprintf(stderr, "error: %s\n", fc_last_error_message());
        return 1;
    }
    FcMetrics m = fc_display_list_metrics(dl);
    size_t n = fc_display_list_item_count(dl);
    printf("ir v%u: width=%.3f ink=[%.3f, %.3f] ascent=%.3f descent=%.3f items=%zu\n", fc_ir_version(), m.width,
           m.ink_left, m.ink_right, m.ascent, m.descent, n);
    if (m.ink_left > 0.0f || m.ink_right < m.width) {
        return 1;
    }
    for (size_t i = 0; i < n; i++) {
        FcItem it;
        fc_display_list_item(dl, i, &it);
        if (it.kind == FC_ITEM_GLYPH) {
            printf("  glyph U+%04X at (%.3f, %.3f) scale %.2f\n", it.codepoint, it.x, it.y, it.scale);
        } else {
            printf("  rule  at (%.3f, %.3f) %.3f x %.3f\n", it.x, it.y, it.width, it.height);
        }
    }
    fc_display_list_free(dl);

    /* Paths: filled outlines, command by command. */
    if (fc_render_latex("\\cancel{x}", NULL, &dl) != FC_STATUS_OK) {
        return 1;
    }
    FcItem line;
    fc_display_list_item(dl, 1, &line);
    if (line.kind != FC_ITEM_PATH) {
        return 1;
    }
    printf("path:");
    for (size_t k = 0; k < fc_display_list_item_path_count(dl, 1); k++) {
        FcPathCommand cmd;
        if (!fc_display_list_item_path_command(dl, 1, k, &cmd)) {
            return 1;
        }
        if (cmd.verb == FC_PATH_CLOSE) {
            printf(" Z");
        } else {
            printf(" %c%.3f,%.3f", cmd.verb == FC_PATH_MOVE_TO ? 'M' : 'L', cmd.x, cmd.y);
        }
    }
    printf("\n");
    fc_display_list_free(dl);

    /* Colors: an item without one is drawn in the host's color. */
    if (fc_render_latex("a \\textcolor{red}{b}", NULL, &dl) != FC_STATUS_OK) {
        return 1;
    }
    FcColor c;
    if (fc_display_list_item_color(dl, 0, &c)) {
        return 1;
    }
    if (!fc_display_list_item_color(dl, 1, &c) || c.r != 255 || c.g != 0 || c.a != 255) {
        return 1;
    }
    printf("colors: item 1 is #%02x%02x%02x\n", c.r, c.g, c.b);
    fc_display_list_free(dl);

    /* Glyph runs, rules and fills in painting order, and glyph outlines. */
    if (fc_render_latex("\\frac{ab}{\\cancel{c}}", NULL, &dl) != FC_STATUS_OK) {
        return 1;
    }
    size_t op_count = 0;
    const uint8_t *ops = fc_display_list_ops(dl, &op_count);
    size_t run = 0, rule = 0, fill = 0;
    for (size_t i = 0; i < op_count; i++) {
        if (ops[i] == FC_OP_RUN) {
            FcGlyphRun r;
            if (!fc_display_list_run(dl, run++, &r) || r.count == 0) {
                return 1;
            }
        } else if (ops[i] == FC_OP_RULE) {
            FcRule r;
            if (!fc_display_list_rule(dl, rule++, &r)) {
                return 1;
            }
        } else {
            FcFill f;
            if (!fc_display_list_fill(dl, fill++, &f) || f.verbs[0] != FC_PATH_MOVE_TO) {
                return 1;
            }
        }
    }
    FcGlyphOutlines *outlines = fc_glyph_outlines(dl);
    printf("ops: %zu runs, %zu rules, %zu fills; %zu outlines; alt text: %s\n", run, rule, fill,
           fc_glyph_outlines_count(outlines), fc_display_list_alt_text(dl));
    fc_glyph_outlines_free(outlines);
    fc_display_list_free(dl);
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
        printf(" [width %.3f, penalty %d, glue %.3f]", fc_display_list_metrics(fc_segments_list(segs, i)).width,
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
        const FcDisplayList *list = fc_document_list(doc, i);
        if (list == NULL) {
            return 1;
        }
        FcTag tag;
        FcLink link;
        if (fc_display_list_tag(list, 0, &tag)) {
            printf("formula %zu: tag %s (label %s) at x=%.3f\n", i, tag.text, tag.label ? tag.label : "-", tag.x);
        }
        if (fc_display_list_link(list, 0, &link)) {
            printf("formula %zu: link to %s, %s\n", i, link.label, link.defined ? "defined" : "undefined");
        }
    }
    fc_document_free(doc);

    if (fc_render_latex("\\nope", NULL, &dl) != FC_STATUS_PARSE_ERROR || dl != NULL) {
        return 1;
    }
    printf("expected error: %s\n", fc_last_error_message());

    /* noerrors: a formula with an error is shown as its source. */
    const char *noerrors[] = {"noerrors"};
    FcRenderOptions recover = {.packages = noerrors, .package_count = 1};
    if (fc_render_latex_recover("\\nope", &recover, &dl) != FC_STATUS_RECOVERED || dl == NULL) {
        return 1;
    }
    printf("recovered: %zu items, error: %s\n", fc_display_list_item_count(dl), fc_last_error_message());
    fc_display_list_free(dl);

    /* Composition IR v2 incremental session smoke check. */
    FcSession *sess = fc_session_with_source("\\frac{a+b}{c+d}", FC_MATH_MODE_DISP);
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
    FcCaretBox caret = fc_session_caret_rect(sess, 6, 1);
    FcHitOutcome hit = fc_session_hit_test(sess, caret.u + 1024, caret.v_base + 4096);
    printf("ir v2 session: cmds=%zu hits=%u reused_cst=%u hit_off=%zu\n", cmd_count, st.frame_hits, st.cst_reused,
           hit.utf8_offset);
    fc_session_free(sess);
    return 0;
}
