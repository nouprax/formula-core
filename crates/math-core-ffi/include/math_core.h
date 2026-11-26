/* math-core C API. Keep in sync with crates/math-core-ffi/src/lib.rs. */
#ifndef MATH_CORE_H
#define MATH_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct McDisplayList McDisplayList;

typedef enum McStatus {
    MC_STATUS_OK = 0,
    MC_STATUS_INVALID_ARGUMENT = 1,
    MC_STATUS_PARSE_ERROR = 2,
} McStatus;

typedef enum McStyle {
    MC_STYLE_TEXT = 0,
    MC_STYLE_DISPLAY = 1,
} McStyle;

typedef enum McItemKind {
    MC_ITEM_GLYPH = 0,
    MC_ITEM_RULE = 1,
} McItemKind;

/* All lengths are in em of the base font size. Origin is the left end of the
 * baseline; y grows downwards. `width` is the advance (where following text
 * starts); the ink spans [ink_left, ink_right] x [-ascent, descent], with
 * ink_left <= 0 and ink_right >= width. Size views from the ink bounds:
 * italic glyphs can overhang their advance. */
typedef struct McMetrics {
    float width;
    float ascent;
    float descent;
    float ink_left;
    float ink_right;
} McMetrics;

/* Glyph: (x, y) is the baseline origin, width/height are 0.
 * Rule:  (x, y) is the top-left corner, glyph fields are 0. */
typedef struct McItem {
    McItemKind kind;
    uint16_t font;
    uint16_t glyph_id;
    uint32_t codepoint;
    float x;
    float y;
    float scale;
    float width;
    float height;
} McItem;

uint32_t mc_ir_version(void);

/* The bundled math font (OpenType). Load it to draw the glyph ids of a display
 * list. Static data: do not free. */
const uint8_t *mc_bundled_font_data(size_t *len);

/* Last error on the calling thread, or NULL. Valid until the next mc_* call. */
const char *mc_last_error_message(void);

/* On success *out receives a display list to release with mc_display_list_free. */
McStatus mc_render_latex(const char *latex_utf8, McStyle style, McDisplayList **out);
void mc_display_list_free(McDisplayList *dl);

McMetrics mc_display_list_metrics(const McDisplayList *dl);
size_t mc_display_list_item_count(const McDisplayList *dl);
bool mc_display_list_item(const McDisplayList *dl, size_t index, McItem *out);

#ifdef __cplusplus
}
#endif

#endif /* MATH_CORE_H */
