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

typedef struct FcGlyphOutlines FcGlyphOutlines;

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

/* What fc_display_list_ops lists, in painting order: the k-th FC_OP_RUN is
 * run k, and so on. */
typedef enum FcOp {
    FC_OP_RUN = 0,  /* fc_display_list_run */
    FC_OP_RULE = 1, /* fc_display_list_rule */
    FC_OP_FILL = 2, /* fc_display_list_fill */
} FcOp;

/* Consecutive glyphs of one font, scale and color: what one native glyph-run
 * call draws (DWRITE_GLYPH_RUN, CTFontDrawGlyphs). glyph_ids[i] is drawn at
 * (positions[2i], positions[2i + 1]), its baseline origin, at scale times the
 * font size. Without a color (has_color false), the host's text color. The
 * arrays are owned by the display list. */
typedef struct FcGlyphRun {
    uint16_t font;
    float scale;
    bool has_color;
    FcColor color;
    size_t count;
    const uint16_t *glyph_ids;
    const float *positions;
    const uint32_t *codepoints;
} FcGlyphRun;

/* A filled rectangle, (x, y) its top-left corner. */
typedef struct FcRule {
    float x;
    float y;
    float width;
    float height;
    bool has_color;
    FcColor color;
} FcRule;

/* A filled outline (nonzero winding): verbs are FcPathVerb values, each taking
 * its points from coords in order (move and line one x, y pair, quad two,
 * cubic three, close none). Owned by what it came from. */
typedef struct FcFill {
    size_t verb_count;
    const uint8_t *verbs;
    size_t coord_count;
    const float *coords;
    bool has_color;
    FcColor color;
} FcFill;

/* The bundled font's vertical metrics in em, positive distances from the
 * baseline. */
typedef struct FcFontMetrics {
    float ascender;
    float descender;
    float line_gap;
    float x_height;
    float cap_height;
    float axis_height;
} FcFontMetrics;

uint32_t fc_ir_version(void);
FcFontMetrics fc_bundled_font_metrics(void);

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
 * drop it when the line breaks there. For the last segment, the space after
 * an explicit break that ends the formula, else 0. */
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

/* The list as glyph runs, rules and fills, in painting order: the kinds
 * (FcOp values, *count of them, owned by the list), then each by index. The
 * per-item accessors above give the same list item by item. */
const uint8_t *fc_display_list_ops(const FcDisplayList *dl, size_t *count);
size_t fc_display_list_run_count(const FcDisplayList *dl);
bool fc_display_list_run(const FcDisplayList *dl, size_t index, FcGlyphRun *out);
size_t fc_display_list_rule_count(const FcDisplayList *dl);
bool fc_display_list_rule(const FcDisplayList *dl, size_t index, FcRule *out);
size_t fc_display_list_fill_count(const FcDisplayList *dl);
bool fc_display_list_fill(const FcDisplayList *dl, size_t index, FcFill *out);
/* The formula's description for accessibility and copying (its source, white
 * space collapsed; the whole formula's for a segment). Owned by the list. */
const char *fc_display_list_alt_text(const FcDisplayList *dl);

/* The outlines of the distinct glyphs of dl, sorted by glyph id, for
 * renderers that cannot draw a glyph by id: in em, y down, from the glyph's
 * baseline origin. Release with fc_glyph_outlines_free. */
FcGlyphOutlines *fc_glyph_outlines(const FcDisplayList *dl);
size_t fc_glyph_outlines_count(const FcGlyphOutlines *outlines);
bool fc_glyph_outlines_get(const FcGlyphOutlines *outlines, size_t index, uint16_t *glyph_id, FcFill *out);
/* The index of glyph_id's outline, or SIZE_MAX. */
size_t fc_glyph_outlines_find(const FcGlyphOutlines *outlines, uint16_t glyph_id);
void fc_glyph_outlines_free(FcGlyphOutlines *outlines);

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

/* =========================================================================
 * Composition IR v2 & Sub-Millisecond Incremental Session C ABI
 * Coordinates are 16.16 fixed-point EmUnit (1 em == 65536, u right, v up).
 * ========================================================================= */

typedef struct FcSession FcSession;

typedef enum FcMathMode {
    FC_MATH_MODE_DISP = 0,
    FC_MATH_MODE_INLINE = 1,
} FcMathMode;

typedef struct FcBounds {
    int32_t width;
    int32_t ascent;
    int32_t descent;
} FcBounds;

typedef struct FcFlatCmd {
    uint8_t op;
    uint8_t slot;
    uint8_t dir_mask;
    uint8_t dashed;
    uint8_t paint_kind;
    uint8_t theme_slot;
    uint16_t pad0;
    uint32_t fixed_color;
    int32_t u;
    int32_t v;
    int32_t width;
    int32_t ascent;
    int32_t descent;
    int32_t thickness;
    int32_t scale;
    uint32_t codepoint;
    uint32_t src_start;
    uint32_t src_end;
} FcFlatCmd;

typedef struct FcStepStats {
    uint32_t cst_rebuilt;
    uint32_t cst_reused;
    uint32_t ir_rebuilt;
    uint32_t ir_reused;
    uint32_t frame_hits;
    uint32_t frame_misses;
    uint32_t cells_computed;
    uint32_t cells_reused;
} FcStepStats;

typedef struct FcHitOutcome {
    size_t utf8_offset;
    uint8_t side;
    uint8_t role;
    uint16_t pad0;
    uint32_t src_start;
    uint32_t src_len;
    int32_t distance;
} FcHitOutcome;

typedef struct FcCaretBox {
    int32_t u;
    int32_t v_base;
    int32_t ascent;
    int32_t descent;
    int32_t scale;
    uint8_t role;
} FcCaretBox;

typedef struct FcRectBox {
    int32_t u;
    int32_t v;
    int32_t width;
    int32_t extent_v;
} FcRectBox;

FcSession *fc_session_create(FcMathMode mode);
FcSession *fc_session_with_source(const char *utf8_src, FcMathMode mode);
void fc_session_free(FcSession *session);
FcStatus fc_session_set_source(FcSession *session, const char *utf8_src);
FcStatus fc_session_edit(FcSession *session, size_t del_start, size_t del_end, const char *insert_utf8);
FcBounds fc_session_bounds(const FcSession *session);
FcStepStats fc_session_stats(const FcSession *session);
const FcFlatCmd *fc_session_tape(const FcSession *session, size_t *out_count);
FcHitOutcome fc_session_hit_test(const FcSession *session, int32_t u, int32_t v);
FcCaretBox fc_session_caret_rect(const FcSession *session, size_t utf8_offset, uint8_t side);
const FcRectBox *fc_session_selection_rects(FcSession *session, size_t start_utf8, size_t end_utf8, size_t *out_count);

#ifdef __cplusplus
}
#endif

#endif /* FORMULA_CORE_H */
