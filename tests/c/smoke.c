#include <stdio.h>
#include "math_core.h"

int main(void) {
    McDisplayList *dl = NULL;
    if (mc_render_latex("x^2 + \\frac{a}{b}", MC_STYLE_DISPLAY, &dl) != MC_STATUS_OK) {
        fprintf(stderr, "error: %s\n", mc_last_error_message());
        return 1;
    }
    McMetrics m = mc_display_list_metrics(dl);
    size_t n = mc_display_list_item_count(dl);
    printf("ir v%u: width=%.3f ink=[%.3f, %.3f] ascent=%.3f descent=%.3f items=%zu\n",
           mc_ir_version(), m.width, m.ink_left, m.ink_right, m.ascent, m.descent, n);
    if (m.ink_left > 0.0f || m.ink_right < m.width) return 1;
    for (size_t i = 0; i < n; i++) {
        McItem it;
        mc_display_list_item(dl, i, &it);
        if (it.kind == MC_ITEM_GLYPH)
            printf("  glyph U+%04X at (%.3f, %.3f) scale %.2f\n", it.codepoint, it.x, it.y, it.scale);
        else
            printf("  rule  at (%.3f, %.3f) %.3f x %.3f\n", it.x, it.y, it.width, it.height);
    }
    mc_display_list_free(dl);

    size_t font_len = 0;
    const uint8_t *font = mc_bundled_font_data(&font_len);
    printf("bundled font: %zu bytes, tag %.4s\n", font_len, (const char *)font);

    if (mc_render_latex("\\nope", MC_STYLE_TEXT, &dl) != MC_STATUS_PARSE_ERROR || dl != NULL) return 1;
    printf("expected error: %s\n", mc_last_error_message());
    return 0;
}
