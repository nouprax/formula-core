/* formula-core C API. Keep in sync with crates/formula-core-ffi/src/lib.rs. */
#ifndef FORMULA_CORE_H
#define FORMULA_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct FcFormula FcFormula;
typedef struct FcDocument FcDocument;
typedef struct FcShapeOutlines FcShapeOutlines;
typedef struct FcSegments FcSegments;
typedef struct FcSession FcSession;

typedef enum FcStatus {
    FC_STATUS_OK = 0,
    FC_STATUS_INVALID_ARGUMENT = 1,
    FC_STATUS_PARSE_ERROR = 2,
    FC_STATUS_DUPLICATE_LABEL = 3, /* fc_render_document: a \label defined twice */
    /* fc_render_latex_recover, fc_render_document with the noerrors package:
     * the formula has an error, and its snapshot shows its source (the message
     * is fc_last_error_message, or fc_document_error) */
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

/* A label defined elsewhere and what \ref shows for it (an FcTag's reference). */
typedef struct FcLabel {
    const char *name;
    const char *reference;
} FcLabel;

/* An option of a package (MathJax's configuration block named after it):
 * e.g. "physics", "arrowdel", "true". FC_STATUS_INVALID_ARGUMENT for a
 * package not known, an option it does not have or a value it may not take. */
typedef struct FcPackageOption {
    const char *package;
    const char *key;
    const char *value;
} FcPackageOption;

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
    const FcPackageOption *package_options;
    size_t package_option_count;
} FcRenderOptions;

/* An equation number or tag, already drawn by the tape: (x, y) is the left
 * end of its baseline (in em, y downwards). Strings are owned by the formula;
 * label is NULL without a \label. */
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

/* A \ref or \eqref area, (x, y) its top-left corner (in em, y downwards).
 * defined is false for an unknown label, shown as ???. The label is owned by
 * the formula. */
typedef struct FcLink {
    const char *label;
    bool defined;
    float x;
    float y;
    float width;
    float height;
} FcLink;

/* Floating-point metrics in em of the base font size. Origin is the left end
 * of the baseline. `width` is the advance; the ink spans [ink_left, ink_right]
 * horizontally, with ink_left <= 0 and ink_right >= width. */
typedef struct FcMetrics {
    float width;
    float ascent;
    float descent;
    float ink_left;
    float ink_right;
} FcMetrics;

typedef enum FcPathVerb {
    FC_PATH_MOVE_TO = 0,
    FC_PATH_LINE_TO = 1,
    FC_PATH_QUAD_TO = 2,  /* control (u1, v1), end (u, v) */
    FC_PATH_CUBIC_TO = 3, /* controls (u1, v1), (u2, v2), end (u, v) */
    FC_PATH_CLOSE = 4,
} FcPathVerb;

/* An sRGB color with alpha (255 is opaque). */
typedef struct FcColor {
    uint8_t r;
    uint8_t g;
    uint8_t b;
    uint8_t a;
} FcColor;

/* A filled outline (nonzero winding) for glyph outlines in glyph-local em
 * (y downwards): verbs are FcPathVerb values, each taking points from coords
 * in order (move and line one x, y pair, quad two, cubic three, close none). */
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

/* =========================================================================
 * Composition IR & Incremental Session C ABI
 * Coordinates are 16.16 fixed-point EmUnit (1 em == 65536, u right, v up).
 * ========================================================================= */

typedef enum FcMathMode {
    FC_MATH_MODE_DISP = 0,
    FC_MATH_MODE_INLINE = 1,
} FcMathMode;

typedef enum FcFlatOp {
    FC_FLAT_OP_FILL_RECT = 0,
    FC_FLAT_OP_STROKE_RECT = 1,
    FC_FLAT_OP_DRAW_CHAR = 2,
    FC_FLAT_OP_DRAW_LINE = 3,
    FC_FLAT_OP_FILL_CONTOUR = 4,
} FcFlatOp;

typedef struct FcBounds {
    int32_t width;
    int32_t ascent;
    int32_t descent;
    int32_t ink_start;
    int32_t ink_end;
} FcBounds;

/* 60-byte flat command in painting order (16.16 EmUnit, u right, v up). */
typedef struct FcFlatCmd {
    uint8_t op;
    uint8_t slot;
    uint8_t dir_mask;
    uint8_t dashed;
    uint8_t paint_kind;
    uint8_t theme_slot;
    uint16_t shape_id;
    uint32_t fixed_color;
    int32_t u;
    int32_t v;
    int32_t width;
    int32_t ascent;
    int32_t descent;
    int32_t thickness;
    int32_t scale;
    uint32_t codepoint;
    uint32_t step_start;
    uint32_t step_count;
    uint32_t src_start;
    uint32_t src_end;
} FcFlatCmd;

/* 28-byte contour path step (16.16 EmUnit, u right, v up). */
typedef struct FcPathStep {
    uint8_t verb;
    uint8_t reserved0;
    uint8_t reserved1;
    uint8_t reserved2;
    int32_t u1;
    int32_t v1;
    int32_t u2;
    int32_t v2;
    int32_t u;
    int32_t v;
} FcPathStep;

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

uint32_t fc_ir_version(void);
FcFontMetrics fc_bundled_font_metrics(void);

/* The bundled math font (OpenType). Load it to draw the shape_ids of a command
 * tape. Static data: do not free. */
const uint8_t *fc_bundled_font_data(size_t *len);

/* Last error on the calling thread, or NULL. Valid until the next fc_* call. */
const char *fc_last_error_message(void);

/* On success *out receives a formula to release with fc_formula_free.
 * options may be NULL: in-line style, no width limit. */
FcStatus fc_render_latex(const char *latex_utf8, const FcRenderOptions *options, FcFormula **out);

/* fc_render_latex, and with the "noerrors" package in options->packages, a
 * formula with an error is laid out as its source, red on yellow (MathJax's
 * noerrors): FC_STATUS_RECOVERED, *out receives the formula (release with
 * fc_formula_free) and fc_last_error_message is the error. */
FcStatus fc_render_latex_recover(const char *latex_utf8, const FcRenderOptions *options, FcFormula **out);

void fc_formula_free(FcFormula *formula);
FcMetrics fc_formula_metrics(const FcFormula *formula);
FcBounds fc_formula_bounds(const FcFormula *formula);
const FcFlatCmd *fc_formula_tape(const FcFormula *formula, size_t *out_count);
const FcPathStep *fc_formula_steps(const FcFormula *formula, size_t *out_count);
const uint8_t *fc_formula_tape_bytes(const FcFormula *formula, size_t *out_len);
const char *fc_formula_alt_text(const FcFormula *formula);
size_t fc_formula_tag_count(const FcFormula *formula);
bool fc_formula_tag(const FcFormula *formula, size_t index, FcTag *out);
size_t fc_formula_link_count(const FcFormula *formula);
bool fc_formula_link(const FcFormula *formula, size_t index, FcLink *out);

/* Deduplicated outlines of the distinct shape_ids of formula, sorted by
 * shape_id, in glyph-local em (y down) from the baseline origin. Release with
 * fc_shape_outlines_free. */
FcShapeOutlines *fc_shape_outlines(const FcFormula *formula);
size_t fc_shape_outlines_count(const FcShapeOutlines *outlines);
bool fc_shape_outlines_get(const FcShapeOutlines *outlines, size_t index, uint16_t *shape_id, FcFill *out);
/* The index of shape_id's outline, or SIZE_MAX. */
size_t fc_shape_outlines_find(const FcShapeOutlines *outlines, uint16_t shape_id);
void fc_shape_outlines_free(FcShapeOutlines *outlines);

/* Cuts an in-line formula where TeX allows a line break (after top-level
 * relations and binary operators), for the host's text engine to wrap.
 * Release with fc_segments_free. */
FcStatus fc_render_latex_segments(const char *latex_utf8, const FcRenderOptions *options, FcSegments **out);
size_t fc_segments_count(const FcSegments *segments);
/* Owned by segments: do not free. NULL if index is out of range. */
const FcFormula *fc_segments_formula(const FcSegments *segments, size_t index);
/* Penalty for breaking after segment index: 10000 never, -10000 always. */
int32_t fc_segments_penalty(const FcSegments *segments, size_t index);
/* Space (em) between segment index and the next: keep it on the same line,
 * drop it when the line breaks there. */
float fc_segments_glue_after(const FcSegments *segments, size_t index);
/* What to draw at the end of the line, on its baseline, if it breaks after
 * segment index (`\*` shows a times sign). Owned by segments: do not free.
 * NULL if there is nothing or index is out of range. */
const FcFormula *fc_segments_pre_break(const FcSegments *segments, size_t index);
void fc_segments_free(FcSegments *segments);

/* Renders formulas in order, as a document: automatic numbers continue from
 * one to the next and \ref sees every \label, even a later one. styles gives
 * each formula's style, or is NULL for options->style throughout. On success
 * *out receives a document to release with fc_document_free. */
FcStatus fc_render_document(const char *const *latex_utf8, const FcStyle *styles, size_t count,
                            const FcRenderOptions *options, FcDocument **out);
size_t fc_document_count(const FcDocument *doc);
FcStatus fc_document_status(const FcDocument *doc, size_t index);
/* Owned by doc: do not free. NULL if the formula failed. */
const FcFormula *fc_document_formula(const FcDocument *doc, size_t index);
/* Owned by doc. NULL if the formula was laid out without an error. */
const char *fc_document_error(const FcDocument *doc, size_t index);
void fc_document_free(FcDocument *doc);

/* Incremental Session entry points. */
FcSession *fc_session_create(FcMathMode mode);
FcSession *fc_session_source(const char *utf8_src, FcMathMode mode);
void fc_session_free(FcSession *session);
FcStatus fc_session_reset(FcSession *session, const char *utf8_src);
FcStatus fc_session_edit(FcSession *session, size_t start_utf8, size_t end_utf8, const char *insert_utf8);
FcBounds fc_session_bounds(const FcSession *session);
FcStepStats fc_session_stats(const FcSession *session);
const FcFlatCmd *fc_session_tape(const FcSession *session, size_t *out_count);
const FcPathStep *fc_session_steps(const FcSession *session, size_t *out_count);
FcShapeOutlines *fc_session_outlines(const FcSession *session);
FcHitOutcome fc_session_hit(const FcSession *session, int32_t u, int32_t v);
FcCaretBox fc_session_caret(const FcSession *session, size_t offset, uint8_t side);
const FcRectBox *fc_session_selection(FcSession *session, size_t start_utf8, size_t end_utf8, size_t *out_count);

#ifdef __cplusplus
}
#endif

#endif /* FORMULA_CORE_H */
