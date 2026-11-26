#include <stdio.h>
#include "formula_core.h"

int main(void) {
    FcDisplayList *dl = NULL;
    FcRenderOptions display = {FC_STYLE_DISPLAY, 0.0f, FC_OVERFLOW_LINEBREAK};
    if (fc_render_latex("x^2 + \\frac{a}{b}", &display, &dl) != FC_STATUS_OK) {
        fprintf(stderr, "error: %s\n", fc_last_error_message());
        return 1;
    }
    FcMetrics m = fc_display_list_metrics(dl);
    size_t n = fc_display_list_item_count(dl);
    printf("ir v%u: width=%.3f ink=[%.3f, %.3f] ascent=%.3f descent=%.3f items=%zu\n",
           fc_ir_version(), m.width, m.ink_left, m.ink_right, m.ascent, m.descent, n);
    if (m.ink_left > 0.0f || m.ink_right < m.width) return 1;
    for (size_t i = 0; i < n; i++) {
        FcItem it;
        fc_display_list_item(dl, i, &it);
        if (it.kind == FC_ITEM_GLYPH)
            printf("  glyph U+%04X at (%.3f, %.3f) scale %.2f\n", it.codepoint, it.x, it.y, it.scale);
        else
            printf("  rule  at (%.3f, %.3f) %.3f x %.3f\n", it.x, it.y, it.width, it.height);
    }
    fc_display_list_free(dl);

    size_t font_len = 0;
    const uint8_t *font = fc_bundled_font_data(&font_len);
    printf("bundled font: %zu bytes, tag %.4s\n", font_len, (const char *)font);

    FcSegments *segs = NULL;
    if (fc_render_latex_segments("a + b = c", NULL, &segs) != FC_STATUS_OK) return 1;
    printf("segments:");
    for (size_t i = 0; i < fc_segments_count(segs); i++)
        printf(" [width %.3f, penalty %d, glue %.3f]",
               fc_display_list_metrics(fc_segments_list(segs, i)).width, fc_segments_penalty(segs, i),
               fc_segments_glue_after(segs, i));
    printf("\n");
    fc_segments_free(segs);

    if (fc_render_latex("\\nope", NULL, &dl) != FC_STATUS_PARSE_ERROR || dl != NULL) return 1;
    printf("expected error: %s\n", fc_last_error_message());
    return 0;
}
