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
    FC_STATUS_DUPLICATE_LABEL = 3, /* fc_render_document: a \label defined twice */
    /* fc_render_latex_recover, fc_render_document with the noerrors package:
     * the formula has an error, and its list shows its source (the message is
     * fc_last_error_message, or fc_document_error) */
    FC_STATUS_RECOVERED = 4,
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

/* Which displays get automatic equation numbers. */
typedef enum FcTagMode {
    FC_TAG_MODE_NONE = 0, /* only explicit \tag */
    FC_TAG_MODE_AMS = 1,  /* the unstarred amsmath environments */
    FC_TAG_MODE_ALL = 2,  /* also every display without an environment */
} FcTagMode;

typedef enum FcTagSide {
    FC_TAG_SIDE_RIGHT = 0,
    FC_TAG_SIDE_LEFT = 1,
} FcTagSide;

/* A label defined elsewhere and what \ref shows for it (an FcTag's
 * reference). */
typedef struct FcLabel {
    const char *name;
    const char *reference;
} FcLabel;

/* max_width is in em; zero or less means unlimited (only forced breaks such
 * as `\\` apply). Displays with equation numbers take the whole width, the
 * numbers at its margin. equation_counter is the number of equations before
 * this formula: the first automatic number is one more. labels may be NULL. */
typedef struct FcRenderOptions {
    FcStyle style;
    float max_width;
    FcOverflow overflow;
    FcTagMode tags;
    FcTagSide tag_side;
    uint32_t equation_counter;
    const FcLabel *labels;
    size_t label_count;
    /* Names of packages to load beyond the default ones, as MathJax's
     * `packages` ("physics"), or NULL. */
    const char *const *packages;
    size_t package_count;
    /* Package options, or NULL. */
    const struct FcPackageOption *package_options;
    size_t package_option_count;
} FcRenderOptions;

/* An option of a package (MathJax's configuration block named after it):
 * e.g. "physics", "arrowdel", "true". FC_STATUS_INVALID_ARGUMENT for a
 * package not known, an option it does not have or a value it may not
 * take. */
typedef struct FcPackageOption {
    const char *package;
    const char *key;
    const char *value;
} FcPackageOption;

/* An equation number or tag, already drawn by the items: (x, y) is the left
 * end of its baseline. Strings are owned by the display list; label is NULL
 * without a \label. */
typedef struct FcTag {
    const char *text;      /* as shown, e.g. "(3)" */
    const char *reference; /* as \ref shows it, e.g. "3" */
    const char *label;
    bool has_number; /* false for a \tag */
    uint32_t number;
    float x;
    float y;
    float width;
} FcTag;

/* A \ref or \eqref area, (x, y) its top-left corner. defined is false for
 * an unknown label, shown as ???. The label is owned by the display list. */
typedef struct FcLink {
    const char *label;
    bool defined;
    float x;
    float y;
    float width;
    float height;
} FcLink;

typedef struct FcDocument FcDocument;

typedef struct FcSegments FcSegments;

typedef enum FcItemKind {
    FC_ITEM_GLYPH = 0,
    FC_ITEM_RULE = 1,
    /* A filled outline (nonzero winding): its bounding box is in x, y, width,
     * height; read its commands with fc_display_list_item_path_command. */
    FC_ITEM_PATH = 2,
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

typedef enum FcPathVerb {
    FC_PATH_MOVE_TO = 0,
    FC_PATH_LINE_TO = 1,
    FC_PATH_QUAD_TO = 2,  /* control (x1, y1), end (x, y) */
    FC_PATH_CUBIC_TO = 3, /* controls (x1, y1), (x2, y2), end (x, y) */
    FC_PATH_CLOSE = 4,
} FcPathVerb;

/* One command of a path item, in em like the rest of the list. */
typedef struct FcPathCommand {
    FcPathVerb verb;
    float x1;
    float y1;
    float x2;
    float y2;
    float x;
    float y;
} FcPathCommand;

/* An sRGB color with alpha (255 is opaque). */
typedef struct FcColor {
    uint8_t r;
    uint8_t g;
    uint8_t b;
    uint8_t a;
} FcColor;

uint32_t fc_ir_version(void);

/* The bundled math font (OpenType). Load it to draw the glyph ids of a display
 * list. Static data: do not free. */
const uint8_t *fc_bundled_font_data(size_t *len);

/* Last error on the calling thread, or NULL. Valid until the next fc_* call. */
const char *fc_last_error_message(void);

/* On success *out receives a display list to release with fc_display_list_free.
 * options may be NULL: in-line style, no width limit. */
FcStatus fc_render_latex(const char *latex_utf8, const FcRenderOptions *options, FcDisplayList **out);

/* fc_render_latex, and with the "noerrors" package in options->packages, a
 * formula with an error is laid out as its source, red on yellow (MathJax's
 * noerrors): FC_STATUS_RECOVERED, *out receives the list (release it with
 * fc_display_list_free) and fc_last_error_message is the error. */
FcStatus fc_render_latex_recover(const char *latex_utf8, const FcRenderOptions *options, FcDisplayList **out);

/* Cuts an in-line formula where TeX allows a line break (after top-level
 * relations and binary operators), for the host's text engine to wrap.
 * Release with fc_segments_free. */
FcStatus fc_render_latex_segments(const char *latex_utf8, const FcRenderOptions *options, FcSegments **out);
size_t fc_segments_count(const FcSegments *segments);
/* Owned by segments: do not free. NULL if index is out of range. */
const FcDisplayList *fc_segments_list(const FcSegments *segments, size_t index);
/* Penalty for breaking after segment index: 10000 never, -10000 always. */
int32_t fc_segments_penalty(const FcSegments *segments, size_t index);
/* Space (em) between segment index and the next: keep it on the same line,
 * drop it when the line breaks there. 0 for the last segment. */
float fc_segments_glue_after(const FcSegments *segments, size_t index);
/* What to draw at the end of the line, on its baseline, if it breaks after
 * segment index (`\*` shows a times sign). Owned by segments: do not free.
 * NULL if there is nothing or index is out of range. */
const FcDisplayList *fc_segments_pre_break(const FcSegments *segments, size_t index);
void fc_segments_free(FcSegments *segments);
void fc_display_list_free(FcDisplayList *dl);

FcMetrics fc_display_list_metrics(const FcDisplayList *dl);
size_t fc_display_list_item_count(const FcDisplayList *dl);
bool fc_display_list_item(const FcDisplayList *dl, size_t index, FcItem *out);
/* The color of item `index` (\color and friends). Returns false, leaving *out
 * as it was, if the item has none: draw it in the host's text color. */
bool fc_display_list_item_color(const FcDisplayList *dl, size_t index, FcColor *out);
/* The commands of path item `index` (0 if it is not a path). */
size_t fc_display_list_item_path_count(const FcDisplayList *dl, size_t index);
bool fc_display_list_item_path_command(const FcDisplayList *dl, size_t index, size_t command, FcPathCommand *out);
size_t fc_display_list_tag_count(const FcDisplayList *dl);
bool fc_display_list_tag(const FcDisplayList *dl, size_t index, FcTag *out);
size_t fc_display_list_link_count(const FcDisplayList *dl);
bool fc_display_list_link(const FcDisplayList *dl, size_t index, FcLink *out);

/* Renders formulas in order, as a document: automatic numbers continue from
 * one to the next and \ref sees every \label, even a later one. styles gives
 * each formula's style, or is NULL for options->style throughout. On success
 * *out receives a document to release with fc_document_free. */
FcStatus fc_render_document(const char *const *latex_utf8, const FcStyle *styles, size_t count,
                            const FcRenderOptions *options, FcDocument **out);
size_t fc_document_count(const FcDocument *doc);
/* FC_STATUS_OK, FC_STATUS_RECOVERED (noerrors showed the formula's source:
 * it has a list and an error), or why formula index failed. */
FcStatus fc_document_status(const FcDocument *doc, size_t index);
/* Owned by doc: do not free. NULL if the formula failed. */
const FcDisplayList *fc_document_list(const FcDocument *doc, size_t index);
/* Owned by doc. NULL if the formula was laid out without an error. */
const char *fc_document_error(const FcDocument *doc, size_t index);
void fc_document_free(FcDocument *doc);

#ifdef __cplusplus
}
#endif

#endif /* FORMULA_CORE_H */
