/* formula-core C API. Keep in sync with crates/formula-core-ffi/src/lib.rs. */
#ifndef FORMULA_CORE_H
#define FORMULA_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct FcDisplayList FcDisplayList;

typedef enum FcStatus {
    FC_STATUS_OK = 0,
    FC_STATUS_INVALID_ARGUMENT = 1,
    FC_STATUS_PARSE_ERROR = 2,
} FcStatus;

typedef enum FcStyle {
    FC_STYLE_TEXT = 0,
    FC_STYLE_DISPLAY = 1,
} FcStyle;

typedef enum FcOverflow {
    FC_OVERFLOW_LINEBREAK = 0, /* break into lines (TeXbook ch. 19) */
    FC_OVERFLOW_SCALE = 1,     /* scale down to fit */
    FC_OVERFLOW_OVERFLOW = 2,  /* leave as is; the host may scroll */
} FcOverflow;

/* max_width is in em; zero or less means unlimited (only forced breaks such
 * as `\\` apply). */
typedef struct FcRenderOptions {
    FcStyle style;
    float max_width;
    FcOverflow overflow;
} FcRenderOptions;

typedef struct FcSegments FcSegments;

typedef enum FcItemKind {
    FC_ITEM_GLYPH = 0,
    FC_ITEM_RULE = 1,
} FcItemKind;

/* All lengths are in em of the base font size. Origin is the left end of the
 * baseline; y grows downwards. `width` is the advance (where following text
 * starts); the ink spans [ink_left, ink_right] x [-ascent, descent], with
 * ink_left <= 0 and ink_right >= width. Size views from the ink bounds:
 * italic glyphs can overhang their advance. */
typedef struct FcMetrics {
    float width;
    float ascent;
    float descent;
    float ink_left;
    float ink_right;
} FcMetrics;

/* Glyph: (x, y) is the baseline origin, width/height are 0.
 * Rule:  (x, y) is the top-left corner, glyph fields are 0. */
typedef struct FcItem {
    FcItemKind kind;
    uint16_t font;
    uint16_t glyph_id;
    uint32_t codepoint;
    float x;
    float y;
    float scale;
    float width;
    float height;
} FcItem;

uint32_t fc_ir_version(void);

/* The bundled math font (OpenType). Load it to draw the glyph ids of a display
 * list. Static data: do not free. */
const uint8_t *fc_bundled_font_data(size_t *len);

/* Last error on the calling thread, or NULL. Valid until the next fc_* call. */
const char *fc_last_error_message(void);

/* On success *out receives a display list to release with fc_display_list_free.
 * options may be NULL: in-line style, no width limit. */
FcStatus fc_render_latex(const char *latex_utf8, const FcRenderOptions *options,
                         FcDisplayList **out);

/* Cuts an in-line formula where TeX allows a line break (after top-level
 * relations and binary operators), for the host's text engine to wrap.
 * Release with fc_segments_free. */
FcStatus fc_render_latex_segments(const char *latex_utf8, const FcRenderOptions *options,
                                  FcSegments **out);
size_t fc_segments_count(const FcSegments *segments);
/* Owned by segments: do not free. NULL if index is out of range. */
const FcDisplayList *fc_segments_list(const FcSegments *segments, size_t index);
/* Penalty for breaking after segment index: 10000 never, -10000 always. */
int32_t fc_segments_penalty(const FcSegments *segments, size_t index);
/* Space (em) between segment index and the next: keep it on the same line,
 * drop it when the line breaks there. 0 for the last segment. */
float fc_segments_glue_after(const FcSegments *segments, size_t index);
void fc_segments_free(FcSegments *segments);
void fc_display_list_free(FcDisplayList *dl);

FcMetrics fc_display_list_metrics(const FcDisplayList *dl);
size_t fc_display_list_item_count(const FcDisplayList *dl);
bool fc_display_list_item(const FcDisplayList *dl, size_t index, FcItem *out);

#ifdef __cplusplus
}
#endif

#endif /* FORMULA_CORE_H */
