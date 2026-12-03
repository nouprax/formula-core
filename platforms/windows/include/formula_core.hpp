// formula-core for Windows: C++17 over the C ABI (formula_core.h), with
// DirectWrite and Direct2D over the unified Composition IR (`IR_VERSION = 1`).
//
//   fc::Renderer math{factory};                      // the math font, loaded from memory
//   fc::Fragment f = math.fragment(latex, size);     // an in-line formula, `size` DIPs to the em
//   text += f.text();                                // into your text, at `position`
//   ... create the IDWriteTextLayout ...
//   f.apply(layout, position, target, brush);        // one inline object per piece
//   target->DrawTextLayout(origin, layout, brush);   // draws the formulas too
//
// Header only; link formula_core_ffi (its import library), d2d1 and dwrite.
// Windows 10 1703 or later (IDWriteFactory5's in-memory font loader).
#ifndef FORMULA_CORE_HPP
#define FORMULA_CORE_HPP

#include <windows.h>
#include <d2d1.h>
#include <dwrite_3.h>
#include <wrl/client.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "formula_core.h"

namespace fc {

using Microsoft::WRL::ComPtr;

/// One em in 16.16 fixed-point `EmUnit` (`65536`).
inline constexpr int32_t one_em = 65536;

/// Optional host theme overrides indexed by semantic `theme_slot` (`0..=13`).
using Theme = std::map<uint8_t, FcColor>;

/// Why a formula could not be laid out, or a DirectWrite call failed.
class Error : public std::runtime_error {
  public:
    Error(FcStatus code, const std::string &message) : std::runtime_error(message), status(code) {}
    /// FC_STATUS_PARSE_ERROR, FC_STATUS_DUPLICATE_LABEL, FC_STATUS_INVALID_ARGUMENT
    /// (an unknown package or option), or FC_STATUS_OK for a failed
    /// DirectWrite or Direct2D call.
    FcStatus status;
};

namespace detail {

constexpr wchar_t object = 0xFFFC;    // U+FFFC OBJECT REPLACEMENT CHARACTER: an inline object
constexpr wchar_t joiner = 0x2060;    // U+2060 WORD JOINER: no line break on either side
constexpr wchar_t nbsp = 0x00A0;      // U+00A0 NO-BREAK SPACE
constexpr wchar_t separator = 0x2028; // U+2028 LINE SEPARATOR: a forced break within the paragraph
constexpr wchar_t embed = 0x202A;     // U+202A LEFT-TO-RIGHT EMBEDDING
constexpr wchar_t pop = 0x202C;       // U+202C POP DIRECTIONAL FORMATTING

constexpr float inv_em = 1.0f / 65536.0f;

constexpr uint8_t op_fill_rect = 0;
constexpr uint8_t op_stroke_rect = 1;
constexpr uint8_t op_draw_char = 2;
constexpr uint8_t op_draw_line = 3;
constexpr uint8_t op_fill_contour = 4;

constexpr uint8_t slant_up = 1;
constexpr uint8_t slant_down = 2;

constexpr uint8_t paint_inherit = 0;
constexpr uint8_t paint_semantic = 1;
constexpr uint8_t paint_fixed_srgb = 2;

inline void check(HRESULT hr, const char *what) {
    if (FAILED(hr)) {
        char text[96];
        snprintf(text, sizeof text, "%s failed: 0x%08lx", what, static_cast<unsigned long>(hr));
        throw Error(FC_STATUS_OK, text);
    }
}

inline std::string message() {
    const char *m = fc_last_error_message();
    return m ? m : "unknown error";
}

/// The C ABI's error as an exception.
[[noreturn]] inline void raise(FcStatus status) { throw Error(status, message()); }

/// IUnknown of static data (the bundled font): DirectWrite then does not
/// copy the bytes.
struct Static final : IUnknown {
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID iid, void **out) override {
        if (iid == __uuidof(IUnknown)) {
            *out = this;
            return S_OK;
        }
        *out = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return 1; }
    ULONG STDMETHODCALLTYPE Release() override { return 1; }
};

/// The bundled math font, loaded from memory for one Renderer (registered
/// with its factory while it lives; not a process-wide cache).
class Face {
  public:
    explicit Face(IDWriteFactory *factory) {
        check(factory->QueryInterface(IID_PPV_ARGS(&factory_)), "IDWriteFactory5 (Windows 10 1703)");
        check(factory_->CreateInMemoryFontFileLoader(&loader_), "CreateInMemoryFontFileLoader");
        check(factory_->RegisterFontFileLoader(loader_.Get()), "RegisterFontFileLoader");
        size_t size = 0;
        const uint8_t *data = fc_bundled_font_data(&size);
        static Static owner;
        check(loader_->CreateInMemoryFontFileReference(factory_.Get(), data, static_cast<UINT32>(size), &owner, &file_),
              "CreateInMemoryFontFileReference");
        BOOL supported = FALSE;
        DWRITE_FONT_FILE_TYPE file_type = DWRITE_FONT_FILE_TYPE_UNKNOWN;
        DWRITE_FONT_FACE_TYPE face_type = DWRITE_FONT_FACE_TYPE_UNKNOWN;
        UINT32 faces = 0;
        check(file_->Analyze(&supported, &file_type, &face_type, &faces), "IDWriteFontFile::Analyze");
        IDWriteFontFile *files[] = {file_.Get()};
        check(factory_->CreateFontFace(face_type, 1, files, 0, DWRITE_FONT_SIMULATIONS_NONE, &face_), "CreateFontFace");
    }
    Face(const Face &) = delete;
    Face &operator=(const Face &) = delete;
    ~Face() { factory_->UnregisterFontFileLoader(loader_.Get()); }

    IDWriteFontFace *face() const { return face_.Get(); }

    /// A font collection of the math font alone, made on first use.
    IDWriteFontCollection *collection() {
        if (!collection_) {
            ComPtr<IDWriteFontSetBuilder1> builder;
            ComPtr<IDWriteFontSetBuilder> plain;
            IDWriteFactory3 *three = factory_.Get();
            check(three->CreateFontSetBuilder(&plain), "CreateFontSetBuilder");
            check(plain.As(&builder), "IDWriteFontSetBuilder1");
            check(builder->AddFontFile(file_.Get()), "AddFontFile");
            ComPtr<IDWriteFontSet> set;
            check(builder->CreateFontSet(&set), "CreateFontSet");
            check(three->CreateFontCollectionFromFontSet(set.Get(), &collection_), "CreateFontCollectionFromFontSet");
        }
        return collection_.Get();
    }

  private:
    ComPtr<IDWriteFactory5> factory_;
    ComPtr<IDWriteInMemoryFontFileLoader> loader_;
    ComPtr<IDWriteFontFile> file_;
    ComPtr<IDWriteFontFace> face_;
    ComPtr<IDWriteFontCollection1> collection_;
};

inline D2D1_COLOR_F color(FcColor c) { return D2D1::ColorF(c.r / 255.0f, c.g / 255.0f, c.b / 255.0f, c.a / 255.0f); }

inline uint32_t key(FcColor c) { return (uint32_t(c.r) << 24) | (uint32_t(c.g) << 16) | (uint32_t(c.b) << 8) | c.a; }

inline FcColor unpack_color(uint32_t c) {
    return FcColor{static_cast<uint8_t>((c >> 24) & 0xFFu), static_cast<uint8_t>((c >> 16) & 0xFFu),
                   static_cast<uint8_t>((c >> 8) & 0xFFu), static_cast<uint8_t>(c & 0xFFu)};
}

inline bool resolve_paint(uint8_t paint_kind, uint8_t theme_slot, uint32_t fixed_color, const Theme *theme,
                          FcColor &out) {
    if (paint_kind == paint_inherit) {
        return false;
    }
    if (paint_kind == paint_semantic) {
        if (theme) {
            auto it = theme->find(theme_slot);
            if (it != theme->end()) {
                out = it->second;
                return true;
            }
        }
        if (theme_slot == 0) {
            return false;
        }
        out = unpack_color(fixed_color);
        return true;
    }
    if (paint_kind == paint_fixed_srgb) {
        out = unpack_color(fixed_color);
        return true;
    }
    return false;
}

inline void add_rect_figure(ID2D1GeometrySink *sink, float x, float y, float w, float h) {
    if (w <= 0.0f || h <= 0.0f) {
        return;
    }
    sink->BeginFigure({x, y}, D2D1_FIGURE_BEGIN_FILLED);
    D2D1_POINT_2F corners[] = {{x + w, y}, {x + w, y + h}, {x, y + h}};
    sink->AddLines(corners, 3);
    sink->EndFigure(D2D1_FIGURE_END_CLOSED);
}

inline void add_slant_figure(ID2D1GeometrySink *sink, float ax, float ay, float bx, float by, float thickness) {
    float dx = bx - ax;
    float dy = by - ay;
    float len = std::hypot(dx, dy);
    float half = thickness * 0.5f;
    if (len <= 0.0f || half <= 0.0f) {
        return;
    }
    float nx = (-dy / len) * half;
    float ny = (dx / len) * half;
    sink->BeginFigure({ax + nx, ay + ny}, D2D1_FIGURE_BEGIN_FILLED);
    D2D1_POINT_2F corners[] = {{bx + nx, by + ny}, {bx - nx, by - ny}, {ax - nx, ay - ny}};
    sink->AddLines(corners, 3);
    sink->EndFigure(D2D1_FIGURE_END_CLOSED);
}

/// A flat command tape (`FcFlatCmd` + `FcPathStep`) prepared at one DIP size for Direct2D:
/// consecutive `DrawChar` commands sharing `(scale, resolvedColor)` are batched into
/// `DWRITE_GLYPH_RUN`s, while `FillRect`, `StrokeRect`, `DrawLine`, and `FillContour`
/// are converted from `(u right, v up)` `EmUnit` to Direct2D `y`-down DIPs.
class Paint {
  public:
    Paint(const Paint &) = delete;
    Paint &operator=(const Paint &) = delete;
    Paint(Paint &&) = default;

    Paint(const FcFormula *formula, IDWriteFontFace *face, float size, const Theme *theme = nullptr) {
        size_t cmd_count = 0;
        const FcFlatCmd *cmds = fc_formula_tape(formula, &cmd_count);
        size_t step_count = 0;
        const FcPathStep *steps = fc_formula_steps(formula, &step_count);
        build(cmds, cmd_count, steps, step_count, face, size, theme);
    }

    Paint(const FcFlatCmd *cmds, size_t cmd_count, const FcPathStep *steps, size_t step_count, IDWriteFontFace *face,
          float size, const Theme *theme = nullptr) {
        build(cmds, cmd_count, steps, step_count, face, size, theme);
    }

    /// Draws it with its baseline origin at `origin`. Parts without an explicit color
    /// take `brush`; colored parts take a cached solid brush from `brushes`.
    void draw(ID2D1RenderTarget *target, D2D1_POINT_2F origin, ID2D1Brush *brush,
              std::map<uint32_t, ComPtr<ID2D1SolidColorBrush>> &brushes) {
        auto pick = [&](bool colored, FcColor c) -> ID2D1Brush * {
            if (!colored) {
                return brush;
            }
            ComPtr<ID2D1SolidColorBrush> &b = brushes[key(c)];
            if (!b) {
                check(target->CreateSolidColorBrush(color(c), &b), "CreateSolidColorBrush");
            }
            return b.Get();
        };
        auto dash_style = [&](ID2D1StrokeStyle **out_style) {
            if (!dashed_stroke_) {
                ComPtr<ID2D1Factory> factory;
                target->GetFactory(&factory);
                const FLOAT dashes[] = {3.0f, 2.0f};
                D2D1_STROKE_STYLE_PROPERTIES props =
                    D2D1::StrokeStyleProperties(D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_FLAT,
                                                D2D1_LINE_JOIN_MITER, 10.0f, D2D1_DASH_STYLE_CUSTOM, 0.0f);
                check(factory->CreateStrokeStyle(props, dashes, 2, &dashed_stroke_), "CreateStrokeStyle");
            }
            *out_style = dashed_stroke_.Get();
        };

        size_t run_idx = 0, rect_idx = 0, line_idx = 0, contour_idx = 0;
        for (Kind kind : kinds_) {
            switch (kind) {
            case Kind::run: {
                Run &r = runs_[run_idx++];
                target->DrawGlyphRun(origin, &r.run, pick(r.colored, r.color), DWRITE_MEASURING_MODE_NATURAL);
                break;
            }
            case Kind::fill_rect: {
                const RectCmd &r = rects_[rect_idx++];
                D2D1_RECT_F box{origin.x + r.x, origin.y + r.y, origin.x + r.x + r.width, origin.y + r.y + r.height};
                target->FillRectangle(box, pick(r.colored, r.color));
                break;
            }
            case Kind::stroke_rect: {
                const RectCmd &r = rects_[rect_idx++];
                float half = r.thickness * 0.5f;
                float sw = std::max(0.0f, r.width - r.thickness);
                float sh = std::max(0.0f, r.height - r.thickness);
                D2D1_RECT_F box{origin.x + r.x + half, origin.y + r.y + half, origin.x + r.x + half + sw,
                                origin.y + r.y + half + sh};
                ID2D1StrokeStyle *style = nullptr;
                if (r.dashed) {
                    dash_style(&style);
                }
                target->DrawRectangle(box, pick(r.colored, r.color), r.thickness, style);
                break;
            }
            case Kind::draw_line: {
                const LineCmd &ln = lines_[line_idx++];
                ID2D1StrokeStyle *style = nullptr;
                if (ln.dashed) {
                    dash_style(&style);
                }
                ID2D1Brush *ink = pick(ln.colored, ln.color);
                if (ln.dir_mask & slant_up) {
                    target->DrawLine({origin.x + ln.x0, origin.y + ln.y_bot}, {origin.x + ln.x1, origin.y + ln.y_top},
                                     ink, ln.thickness, style);
                }
                if (ln.dir_mask & slant_down) {
                    target->DrawLine({origin.x + ln.x0, origin.y + ln.y_top}, {origin.x + ln.x1, origin.y + ln.y_bot},
                                     ink, ln.thickness, style);
                }
                break;
            }
            case Kind::contour: {
                ContourCmd &f = contours_[contour_idx++];
                ID2D1Geometry *shape = f.shape(target);
                D2D1_MATRIX_3X2_F m;
                target->GetTransform(&m);
                target->SetTransform(D2D1::Matrix3x2F::Translation(origin.x, origin.y) * m);
                target->FillGeometry(shape, pick(f.colored, f.color));
                target->SetTransform(m);
                break;
            }
            }
        }
    }

    /// Its outline as figures of `sink` (glyphs, rules, borders, slants and contours),
    /// with baseline origin at `(0, 0)`, `y` down.
    void outline(ID2D1GeometrySink *sink) const {
        size_t run_idx = 0, rect_idx = 0, line_idx = 0, contour_idx = 0;
        for (Kind kind : kinds_) {
            switch (kind) {
            case Kind::run: {
                const Run &r = runs_[run_idx++];
                check(r.run.fontFace->GetGlyphRunOutline(r.run.fontEmSize, r.run.glyphIndices, r.run.glyphAdvances,
                                                         r.run.glyphOffsets, r.run.glyphCount, FALSE, FALSE, sink),
                      "GetGlyphRunOutline");
                break;
            }
            case Kind::fill_rect: {
                const RectCmd &r = rects_[rect_idx++];
                add_rect_figure(sink, r.x, r.y, r.width, r.height);
                break;
            }
            case Kind::stroke_rect: {
                const RectCmd &r = rects_[rect_idx++];
                float th = std::min(r.thickness, std::min(r.width * 0.5f, r.height * 0.5f));
                add_rect_figure(sink, r.x, r.y, r.width, th);
                add_rect_figure(sink, r.x, r.y + r.height - th, r.width, th);
                add_rect_figure(sink, r.x, r.y + th, th, std::max(0.0f, r.height - 2.0f * th));
                add_rect_figure(sink, r.x + r.width - th, r.y + th, th, std::max(0.0f, r.height - 2.0f * th));
                break;
            }
            case Kind::draw_line: {
                const LineCmd &ln = lines_[line_idx++];
                if (ln.dir_mask & slant_up) {
                    add_slant_figure(sink, ln.x0, ln.y_bot, ln.x1, ln.y_top, ln.thickness);
                }
                if (ln.dir_mask & slant_down) {
                    add_slant_figure(sink, ln.x0, ln.y_top, ln.x1, ln.y_bot, ln.thickness);
                }
                break;
            }
            case Kind::contour:
                contours_[contour_idx++].trace(sink);
                break;
            }
        }
    }

  private:
    enum class Kind : uint8_t { run, fill_rect, stroke_rect, draw_line, contour };

    struct Run {
        int32_t scale_em = 0;
        bool colored = false;
        FcColor color{};
        std::vector<UINT16> ids;
        std::vector<FLOAT> advances;
        std::vector<DWRITE_GLYPH_OFFSET> offsets;
        DWRITE_GLYPH_RUN run{};
    };

    struct RectCmd {
        float x = 0.0f;
        float y = 0.0f;
        float width = 0.0f;
        float height = 0.0f;
        float thickness = 0.0f;
        bool dashed = false;
        bool colored = false;
        FcColor color{};
    };

    struct LineCmd {
        float x0 = 0.0f;
        float y_top = 0.0f;
        float x1 = 0.0f;
        float y_bot = 0.0f;
        float thickness = 0.0f;
        uint8_t dir_mask = 0;
        bool dashed = false;
        bool colored = false;
        FcColor color{};
    };

    struct ContourCmd {
        bool colored = false;
        FcColor color{};
        std::vector<uint8_t> verbs;
        std::vector<float> coords;
        ComPtr<ID2D1PathGeometry> geometry;

        void trace(ID2D1GeometrySink *sink) const {
            size_t c = 0;
            bool open = false;
            auto point = [&]() {
                D2D1_POINT_2F p{coords[c], coords[c + 1]};
                c += 2;
                return p;
            };
            for (uint8_t v : verbs) {
                switch (v) {
                case FC_PATH_MOVE_TO:
                    if (open) {
                        sink->EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink->BeginFigure(point(), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                    break;
                case FC_PATH_LINE_TO:
                    sink->AddLine(point());
                    break;
                case FC_PATH_QUAD_TO: {
                    D2D1_POINT_2F a = point();
                    sink->AddQuadraticBezier({a, point()});
                    break;
                }
                case FC_PATH_CUBIC_TO: {
                    D2D1_POINT_2F a = point();
                    D2D1_POINT_2F b = point();
                    sink->AddBezier({a, b, point()});
                    break;
                }
                default:
                    if (open) {
                        sink->EndFigure(D2D1_FIGURE_END_CLOSED);
                    }
                    open = false;
                    break;
                }
            }
            if (open) {
                sink->EndFigure(D2D1_FIGURE_END_OPEN);
            }
        }

        ID2D1Geometry *shape(ID2D1RenderTarget *target) {
            if (!geometry) {
                ComPtr<ID2D1Factory> factory;
                target->GetFactory(&factory);
                check(factory->CreatePathGeometry(&geometry), "CreatePathGeometry");
                ComPtr<ID2D1GeometrySink> sink;
                check(geometry->Open(&sink), "ID2D1PathGeometry::Open");
                sink->SetFillMode(D2D1_FILL_MODE_WINDING);
                trace(sink.Get());
                check(sink->Close(), "ID2D1GeometrySink::Close");
            }
            return geometry.Get();
        }
    };

    void build(const FcFlatCmd *cmds, size_t cmd_count, const FcPathStep *steps, size_t step_count,
               IDWriteFontFace *face, float size, const Theme *theme) {
        const float px_per_unit = size * inv_em;
        for (size_t i = 0; i < cmd_count; i++) {
            const FcFlatCmd &cmd = cmds[i];
            FcColor col{};
            bool colored = resolve_paint(cmd.paint_kind, cmd.theme_slot, cmd.fixed_color, theme, col);

            if (cmd.op == op_draw_char) {
                UINT16 gid = cmd.shape_id;
                if (gid == 0 && cmd.codepoint != 0 && face) {
                    UINT32 cp = cmd.codepoint;
                    face->GetGlyphIndices(&cp, 1, &gid);
                }
                if (gid == 0 || !face) {
                    continue;
                }
                if (kinds_.empty() || kinds_.back() != Kind::run || runs_.back().scale_em != cmd.scale ||
                    runs_.back().colored != colored || (colored && key(runs_.back().color) != key(col))) {
                    kinds_.push_back(Kind::run);
                    Run r;
                    r.scale_em = cmd.scale;
                    r.colored = colored;
                    r.color = col;
                    runs_.push_back(std::move(r));
                }
                Run &active = runs_.back();
                active.ids.push_back(gid);
                active.advances.push_back(0.0f);
                // DWRITE_GLYPH_OFFSET::ascenderOffset is positive upward, matching `cmd.v` (`v` up)!
                active.offsets.push_back(
                    {static_cast<float>(cmd.u) * px_per_unit, static_cast<float>(cmd.v) * px_per_unit});
            } else if (cmd.op == op_fill_rect) {
                float rx = static_cast<float>(cmd.u) * px_per_unit;
                float ry = -static_cast<float>(int64_t(cmd.v) + int64_t(cmd.ascent)) * px_per_unit;
                float rw = static_cast<float>(cmd.width) * px_per_unit;
                float rh = static_cast<float>(int64_t(cmd.ascent) + int64_t(cmd.descent)) * px_per_unit;
                kinds_.push_back(Kind::fill_rect);
                rects_.push_back(RectCmd{rx, ry, rw, rh, 0.0f, false, colored, col});
            } else if (cmd.op == op_stroke_rect) {
                float th = static_cast<float>(cmd.thickness) * px_per_unit;
                if (th <= 0.0f) {
                    continue;
                }
                float rx = static_cast<float>(cmd.u) * px_per_unit;
                float ry = -static_cast<float>(int64_t(cmd.v) + int64_t(cmd.ascent)) * px_per_unit;
                float rw = static_cast<float>(cmd.width) * px_per_unit;
                float rh = static_cast<float>(int64_t(cmd.ascent) + int64_t(cmd.descent)) * px_per_unit;
                kinds_.push_back(Kind::stroke_rect);
                rects_.push_back(RectCmd{rx, ry, rw, rh, th, cmd.dashed != 0, colored, col});
            } else if (cmd.op == op_draw_line) {
                float th = static_cast<float>(cmd.thickness) * px_per_unit;
                if (cmd.dir_mask == 0 || th <= 0.0f) {
                    continue;
                }
                float x0 = static_cast<float>(cmd.u) * px_per_unit;
                float x1 = static_cast<float>(int64_t(cmd.u) + int64_t(cmd.width)) * px_per_unit;
                float y_top = -static_cast<float>(int64_t(cmd.v) + int64_t(cmd.ascent)) * px_per_unit;
                float y_bot = -static_cast<float>(int64_t(cmd.v) - int64_t(cmd.descent)) * px_per_unit;
                kinds_.push_back(Kind::draw_line);
                lines_.push_back(LineCmd{x0, y_top, x1, y_bot, th, cmd.dir_mask, cmd.dashed != 0, colored, col});
            } else if (cmd.op == op_fill_contour) {
                size_t start = static_cast<size_t>(cmd.step_start);
                size_t count = static_cast<size_t>(cmd.step_count);
                if (count == 0 || !steps || start + count > step_count) {
                    continue;
                }
                ContourCmd contour;
                contour.colored = colored;
                contour.color = col;
                contour.verbs.reserve(count);
                contour.coords.reserve(count * 2);
                for (size_t k = 0; k < count; k++) {
                    const FcPathStep &st = steps[start + k];
                    contour.verbs.push_back(st.verb);
                    switch (st.verb) {
                    case FC_PATH_MOVE_TO:
                    case FC_PATH_LINE_TO:
                        contour.coords.push_back(static_cast<float>(st.u) * px_per_unit);
                        contour.coords.push_back(-static_cast<float>(st.v) * px_per_unit);
                        break;
                    case FC_PATH_QUAD_TO:
                        contour.coords.push_back(static_cast<float>(st.u1) * px_per_unit);
                        contour.coords.push_back(-static_cast<float>(st.v1) * px_per_unit);
                        contour.coords.push_back(static_cast<float>(st.u) * px_per_unit);
                        contour.coords.push_back(-static_cast<float>(st.v) * px_per_unit);
                        break;
                    case FC_PATH_CUBIC_TO:
                        contour.coords.push_back(static_cast<float>(st.u1) * px_per_unit);
                        contour.coords.push_back(-static_cast<float>(st.v1) * px_per_unit);
                        contour.coords.push_back(static_cast<float>(st.u2) * px_per_unit);
                        contour.coords.push_back(-static_cast<float>(st.v2) * px_per_unit);
                        contour.coords.push_back(static_cast<float>(st.u) * px_per_unit);
                        contour.coords.push_back(-static_cast<float>(st.v) * px_per_unit);
                        break;
                    default:
                        break;
                    }
                }
                kinds_.push_back(Kind::contour);
                contours_.push_back(std::move(contour));
            }
        }

        for (Run &r : runs_) {
            r.run = DWRITE_GLYPH_RUN{face,
                                     static_cast<float>(r.scale_em) * px_per_unit,
                                     static_cast<UINT32>(r.ids.size()),
                                     r.ids.data(),
                                     r.advances.data(),
                                     r.offsets.data(),
                                     FALSE,
                                     0};
        }
    }

    std::vector<Kind> kinds_;
    std::vector<Run> runs_;
    std::vector<RectCmd> rects_;
    std::vector<LineCmd> lines_;
    std::vector<ContourCmd> contours_;
    ComPtr<ID2D1StrokeStyle> dashed_stroke_;
};

} // namespace detail

/// UTF-8 to UTF-16, for DirectWrite.
inline std::wstring widen(std::string_view text) {
    if (text.empty()) {
        return {};
    }
    int n = MultiByteToWideChar(CP_UTF8, 0, text.data(), static_cast<int>(text.size()), nullptr, 0);
    std::wstring out(static_cast<size_t>(n), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, text.data(), static_cast<int>(text.size()), out.data(), n);
    return out;
}

/// Equation numbers: none (only `\tag`), AMS (the numbered environments),
/// or every display.
enum class Numbers { none, ams, all };

/// Where equation numbers go.
enum class Side { right, left };

/// What a display wider than its width does.
enum class Overflow {
    linebreak, ///< breaks into lines where TeX would (the default)
    scale,     ///< shrinks to the width
    overflow,  ///< stays as it is; the host may scroll it
};

/// A renderer's options, as MathJax 4 names them.
struct Options {
    Numbers tags = Numbers::none;
    Side side = Side::right;
    /// Equations before the first formula: its first number is one more.
    uint32_t counter = 0;
    /// Labels defined elsewhere, and what `\ref` shows for them.
    std::map<std::string, std::string> labels;
    /// Packages beyond the default ones, by MathJax's names ("noerrors").
    std::vector<std::string> packages;
    /// Packages' options, by package and key, as MathJax's blocks.
    std::map<std::string, std::map<std::string, std::string>> config;
    Overflow overflow = Overflow::linebreak;
};

/// An equation number or `\tag` the formula draws; (x, y) is the left end
/// of its baseline, in em from the formula's baseline origin, y down.
struct Tag {
    std::string text;      ///< as shown, e.g. "(3)"
    std::string reference; ///< as `\ref` shows it, e.g. "3"
    std::optional<std::string> label;
    std::optional<uint32_t> number; ///< none for a `\tag`
    float x, y, width;
};

/// A `\ref` or `\eqref` area, in em from the formula's baseline origin,
/// y down; (x, y) is its top-left corner. `defined` is false for a label
/// no formula defines (shown as ???).
struct Link {
    std::string label;
    bool defined;
    float x, y, width, height;
};

/// A laid-out formula over `FcFormula`. Lengths are in em of the text it sits
/// in: multiply by the font size. Copies share the same underlying formula.
class Formula {
  public:
    float width() const { return metrics_.width; }     ///< the advance
    float ascent() const { return metrics_.ascent; }   ///< above the baseline
    float descent() const { return metrics_.descent; } ///< below the baseline
    float start() const { return metrics_.ink_left; }  ///< the ink's left end (<= 0)
    float end() const { return metrics_.ink_right; }   ///< the ink's right end (>= width)
    /// Exact 16.16 fixed-point `EmUnit` bounds.
    FcBounds bounds() const { return fc_formula_bounds(formula_); }
    /// A description for accessibility (UI Automation's Name): the
    /// source, white space collapsed. UTF-8.
    const std::string &alt() const { return alt_; }
    const std::vector<Tag> &tags() const { return tags_; }
    const std::vector<Link> &links() const { return links_; }
    /// The underlying C ABI `FcFormula` handle.
    const FcFormula *raw() const { return formula_; }
    IDWriteFontFace *face() const { return face_->face(); }

    /// Contiguous flat `FcFlatCmd` slice (`(ptr, count)`).
    std::pair<const FcFlatCmd *, size_t> tape() const {
        size_t count = 0;
        const FcFlatCmd *ptr = fc_formula_tape(formula_, &count);
        return {ptr, count};
    }

    /// Contiguous `FcPathStep` slice (`(ptr, count)`) referenced by `FillContour` commands.
    std::pair<const FcPathStep *, size_t> steps() const {
        size_t count = 0;
        const FcPathStep *ptr = fc_formula_steps(formula_, &count);
        return {ptr, count};
    }

    /// Encoded `FCTP` binary tape bytes (`(ptr, len)`).
    std::pair<const uint8_t *, size_t> tape_bytes() const {
        size_t len = 0;
        const uint8_t *ptr = fc_formula_tape_bytes(formula_, &len);
        return {ptr, len};
    }

    /// Draws it with its baseline origin at `origin`, `size` DIPs to the
    /// em. Glyphs are batched into `DrawGlyphRun`; parts without an explicit
    /// color take `brush`.
    void draw(ID2D1RenderTarget *target, D2D1_POINT_2F origin, float size, ID2D1Brush *brush,
              const Theme *theme = nullptr) const {
        detail::Paint paint(formula_, face(), size, theme);
        std::map<uint32_t, ComPtr<ID2D1SolidColorBrush>> brushes;
        paint.draw(target, origin, brush, brushes);
    }

    /// Its outline as one geometry, `size` DIPs to the em, its baseline
    /// origin at (0, 0), y down; for drawing without glyphs (a mask, an
    /// export).
    ComPtr<ID2D1PathGeometry> path(ID2D1Factory *factory, float size) const {
        ComPtr<ID2D1PathGeometry> out;
        detail::check(factory->CreatePathGeometry(&out), "CreatePathGeometry");
        ComPtr<ID2D1GeometrySink> sink;
        detail::check(out->Open(&sink), "ID2D1PathGeometry::Open");
        sink->SetFillMode(D2D1_FILL_MODE_WINDING);
        detail::Paint(formula_, face(), size).outline(sink.Get());
        detail::check(sink->Close(), "ID2D1GeometrySink::Close");
        return out;
    }

  private:
    friend class Renderer;
    Formula(std::shared_ptr<const void> owner, const FcFormula *formula, std::shared_ptr<detail::Face> face_holder)
        : owner_(std::move(owner)), formula_(formula), face_(std::move(face_holder)),
          metrics_(fc_formula_metrics(formula)) {
        const char *alt_str = fc_formula_alt_text(formula);
        alt_ = alt_str ? alt_str : "";
        for (size_t i = 0, n = fc_formula_tag_count(formula); i < n; i++) {
            FcTag t{};
            fc_formula_tag(formula, i, &t);
            Tag tag{
                t.text ? t.text : "", t.reference ? t.reference : "", std::nullopt, std::nullopt, t.x, t.y, t.width};
            if (t.label) {
                tag.label = t.label;
            }
            if (t.has_number) {
                tag.number = t.number;
            }
            tags_.push_back(std::move(tag));
        }
        for (size_t i = 0, n = fc_formula_link_count(formula); i < n; i++) {
            FcLink l{};
            fc_formula_link(formula, i, &l);
            links_.push_back(Link{l.label ? l.label : "", l.defined, l.x, l.y, l.width, l.height});
        }
    }

    std::shared_ptr<const void> owner_;
    const FcFormula *formula_;
    std::shared_ptr<detail::Face> face_;
    FcMetrics metrics_;
    std::string alt_;
    std::vector<Tag> tags_;
    std::vector<Link> links_;
};

/// Stateful sub-millisecond incremental TeX editing session (`FcSession`)
/// exposing `FcFlatCmd` tapes, `FcPathStep` contours, Direct2D rendering,
/// and spatial hit-test / caret / selection queries.
class Session {
  public:
    explicit Session(bool display = true)
        : session_(fc_session_create(display ? FC_MATH_MODE_DISP : FC_MATH_MODE_INLINE)) {
        if (!session_) {
            detail::raise(FC_STATUS_INVALID_ARGUMENT);
        }
    }

    /// Creates an incremental `Session` initialized with UTF-8 `latex`.
    static Session source(std::string_view latex, bool display = true) {
        std::string src(latex);
        FcSession *raw_sess = fc_session_source(src.c_str(), display ? FC_MATH_MODE_DISP : FC_MATH_MODE_INLINE);
        if (!raw_sess) {
            detail::raise(FC_STATUS_INVALID_ARGUMENT);
        }
        return Session(raw_sess);
    }

    Session(const Session &) = delete;
    Session &operator=(const Session &) = delete;

    Session(Session &&other) noexcept : session_(std::exchange(other.session_, nullptr)) {}
    Session &operator=(Session &&other) noexcept {
        if (this != &other) {
            fc_session_free(session_);
            session_ = std::exchange(other.session_, nullptr);
        }
        return *this;
    }

    ~Session() { fc_session_free(session_); }

    /// Replaces the entire UTF-8 TeX source buffer.
    void reset(std::string_view latex) {
        std::string src(latex);
        FcStatus s = fc_session_reset(session_, src.c_str());
        if (s != FC_STATUS_OK) {
            detail::raise(s);
        }
    }

    /// Applies an incremental UTF-8 byte edit `[start, end)` -> `text`.
    void edit(size_t start, size_t end, std::string_view text) {
        std::string ins(text);
        FcStatus s = fc_session_edit(session_, start, end, ins.c_str());
        if (s != FC_STATUS_OK) {
            detail::raise(s);
        }
    }

    /// Root box and ink bounds in 16.16 `EmUnit` (`1 em == 65536`).
    FcBounds bounds() const { return fc_session_bounds(session_); }

    /// Incremental CST/IR/frame/table reuse statistics from the last step.
    FcStepStats stats() const { return fc_session_stats(session_); }

    /// Contiguous flat `FcFlatCmd` slice (`(ptr, count)`).
    std::pair<const FcFlatCmd *, size_t> tape() const {
        size_t count = 0;
        const FcFlatCmd *ptr = fc_session_tape(session_, &count);
        return {ptr, count};
    }

    /// Contiguous `FcPathStep` slice (`(ptr, count)`).
    std::pair<const FcPathStep *, size_t> steps() const {
        size_t count = 0;
        const FcPathStep *ptr = fc_session_steps(session_, &count);
        return {ptr, count};
    }

    /// Spatial hit-test at `(u, v)` (`u` right, `v` up in `EmUnit`).
    FcHitOutcome hit(int32_t u, int32_t v) const { return fc_session_hit(session_, u, v); }

    /// Scaled caret geometry at `utf8_offset` (`upstream = true` -> side `0`, else `1`).
    FcCaretBox caret(size_t utf8_offset, bool upstream = false) const {
        return fc_session_caret(session_, utf8_offset, upstream ? uint8_t(0) : uint8_t(1));
    }

    /// Highlight boxes in `(u, v)` `EmUnit` for UTF-8 span `[start_utf8, end_utf8)`.
    std::vector<FcRectBox> selection(size_t start_utf8, size_t end_utf8) const {
        size_t count = 0;
        const FcRectBox *ptr = fc_session_selection(session_, start_utf8, end_utf8, &count);
        if (!ptr || count == 0) {
            return {};
        }
        return std::vector<FcRectBox>(ptr, ptr + count);
    }

    /// Draws the current session snapshot on `target` at baseline `origin` and `size` DIPs/em.
    void draw(ID2D1RenderTarget *target, IDWriteFontFace *face, D2D1_POINT_2F origin, float size, ID2D1Brush *brush,
              const Theme *theme = nullptr) const {
        auto [cmds, cmd_count] = tape();
        auto [step_ptr, step_count] = steps();
        detail::Paint paint(cmds, cmd_count, step_ptr, step_count, face, size, theme);
        std::map<uint32_t, ComPtr<ID2D1SolidColorBrush>> brushes;
        paint.draw(target, origin, brush, brushes);
    }

    FcSession *raw() const { return session_; }

  private:
    explicit Session(FcSession *raw_sess) : session_(raw_sess) {}
    FcSession *session_ = nullptr;
};

/// A piece of an in-line formula, cut where TeX allows a line break
/// (docs/ir.md, "Line breaking").
struct Piece {
    Formula formula;
    /// 10000: never break after it; -10000: always.
    int penalty;
    /// The space (em) before the next piece, dropped at a line break.
    float glue;
    /// Drawn at the end of the line if it breaks after this piece: the
    /// pre-break material of TeX's `\discretionary` (the `×` of `\*`).
    std::optional<Formula> discretionary;
};

/// A formula of `recover` or `document`: laid out, or why not. With the
/// noerrors package a formula with an error shows its source, red on
/// yellow, and has both.
struct Outcome {
    std::optional<Formula> formula;
    std::optional<std::string> error;
};

/// The inline object of one formula, or one piece of one, in an
/// IDWriteTextLayout. Its metrics are the formula's box: `width` wide and
/// from `ascent` above to `descent` below the baseline, so the layout puts
/// it on the baseline and makes the line tall enough for it; the ink may
/// overhang the box (GetOverhangMetrics). It draws with Direct2D on the
/// target it was applied with.
class Box final : public IDWriteInlineObject {
  public:
    /// Box's own interface id: QueryInterface with it gives the Box (see
    /// fc::box).
    static constexpr GUID iid = {0x5b1d6f3e, 0x8f0c, 0x4f5e, {0x9a, 0x51, 0x2c, 0x7e, 0x11, 0x43, 0xd0, 0x6a}};

    const Formula &formula() const { return formula_; }
    /// DIPs to the em.
    float size() const { return size_; }
    /// Drawn after it where the line breaks after it (the `×` of `\*`).
    const std::optional<Formula> &mark() const { return mark_; }
    /// The alt text, on a formula's first piece only.
    const std::string &alt() const { return alt_; }
    /// Where its character is in the layout.
    UINT32 position() const { return position_; }
    /// Its advance in the layout, in DIPs.
    float advance() const { return advance_; }
    /// Where the formula's baseline origin is, from the box's left end
    /// (a display is centered in its box).
    float inset() const { return inset_; }

    /// Whether the layout broke the line right after it, so that it draws
    /// its mark: the character after it (its glue) ends a line that is not
    /// the last of its paragraph.
    bool broken() const {
        if (!mark_ || !layout_) {
            return false;
        }
        FLOAT x, here, there;
        DWRITE_HIT_TEST_METRICS m, n;
        // The piece is followed by its space, which stays on its line; the
        // next line, if the line breaks there, starts after it. A
        // paragraph's end is no break: its newline belongs to the line it
        // ends.
        if (FAILED(layout_->HitTestTextPosition(position_ + 1, FALSE, &x, &here, &m)) ||
            FAILED(layout_->HitTestTextPosition(position_ + 2, FALSE, &x, &there, &n))) {
            return false;
        }
        return there > here + m.height / 2;
    }

    // IUnknown
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void **out) override {
        if (id == __uuidof(IUnknown) || id == __uuidof(IDWriteInlineObject) || id == iid) {
            *out = static_cast<IDWriteInlineObject *>(this);
            AddRef();
            return S_OK;
        }
        *out = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return ++count_; }
    ULONG STDMETHODCALLTYPE Release() override {
        ULONG n = --count_;
        if (n == 0) {
            delete this;
        }
        return n;
    }

    // IDWriteInlineObject
    HRESULT STDMETHODCALLTYPE Draw(void *, IDWriteTextRenderer *, FLOAT x, FLOAT y, BOOL, BOOL,
                                   IUnknown *effect) override {
        if (!target_) {
            return S_OK;
        }
        // A brush set as the range's drawing effect colors it, as it colors
        // text; else the text's brush.
        ComPtr<ID2D1Brush> active_brush;
        if (!effect || FAILED(effect->QueryInterface(IID_PPV_ARGS(&active_brush)))) {
            active_brush = brush_;
        }
        try {
            D2D1_POINT_2F origin{x + inset_, y + formula_.ascent() * size_};
            paint_.draw(target_.Get(), origin, active_brush.Get(), brushes_);
            if (mark_ && broken()) {
                if (!marked_) {
                    marked_.emplace(mark_->raw(), mark_->face(), size_);
                }
                marked_->draw(target_.Get(), {origin.x + formula_.width() * size_, origin.y}, active_brush.Get(),
                              brushes_);
            }
        } catch (const Error &) {
            return E_FAIL;
        }
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetMetrics(DWRITE_INLINE_OBJECT_METRICS *out) override {
        *out = {advance_, (formula_.ascent() + formula_.descent()) * size_, formula_.ascent() * size_, FALSE};
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetOverhangMetrics(DWRITE_OVERHANG_METRICS *out) override {
        float left = std::max(0.0f, -(inset_ + formula_.start() * size_));
        float right = std::max(0.0f, inset_ + formula_.end() * size_ - advance_);
        *out = {left, 0, right, 0};
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetBreakConditions(DWRITE_BREAK_CONDITION *before,
                                                 DWRITE_BREAK_CONDITION *after) override {
        // The characters around it decide (Fragment::text).
        *before = DWRITE_BREAK_CONDITION_NEUTRAL;
        *after = DWRITE_BREAK_CONDITION_NEUTRAL;
        return S_OK;
    }

  private:
    friend class Fragment;
    Box(Formula formula, float dip_size, std::optional<Formula> mark_opt, std::string alt_str, float adv, float ins,
        IDWriteTextLayout *layout, UINT32 pos, ID2D1RenderTarget *target, ID2D1Brush *brush)
        : formula_(std::move(formula)), size_(dip_size), mark_(std::move(mark_opt)), alt_(std::move(alt_str)),
          advance_(adv), inset_(ins), layout_(layout), position_(pos), target_(target), brush_(brush),
          paint_(formula_.raw(), formula_.face(), dip_size) {}

    ULONG count_ = 1;
    Formula formula_;
    float size_;
    std::optional<Formula> mark_;
    std::string alt_;
    float advance_;
    float inset_;
    // Not owned: the layout owns the box.
    IDWriteTextLayout *layout_;
    UINT32 position_;
    ComPtr<ID2D1RenderTarget> target_;
    ComPtr<ID2D1Brush> brush_;
    detail::Paint paint_;
    std::optional<detail::Paint> marked_;
    std::map<uint32_t, ComPtr<ID2D1SolidColorBrush>> brushes_;
};

/// The Box of an inline object of a layout, or null if it is not one:
/// e.g. layout->GetInlineObject(position, &object, nullptr), then
/// fc::box(object). The layout keeps it alive.
inline Box *box(IDWriteInlineObject *object) {
    if (!object) {
        return nullptr;
    }
    void *out = nullptr;
    if (FAILED(object->QueryInterface(Box::iid, &out))) {
        return nullptr;
    }
    auto *b = static_cast<Box *>(static_cast<IDWriteInlineObject *>(out));
    b->Release();
    return b;
}

/// An in-line formula (or a display) as text for an IDWriteTextLayout:
/// insert `text()` into your text, create the layout, then `apply` it at
/// the position where you inserted it. In-line, it is one inline object
/// per piece, joined by spaces the layout may break at and drops at a
/// line end, inside a left-to-right embedding, so a long formula wraps with
/// the paragraph and reads left to right in right-to-left text.
class Fragment {
  public:
    /// U+FFFC per piece, the characters between them, and the embedding.
    const std::wstring &text() const { return text_; }
    /// A description for accessibility (UI Automation's Name). UTF-8.
    const std::string &alt() const { return alt_; }
    /// Where each piece's U+FFFC is in `text()`.
    const std::vector<UINT32> &offsets() const { return offsets_; }

    /// Puts the formula into `layout`, whose text has `text()` at
    /// `position`: one inline object per piece, and the width of each space
    /// between pieces. The objects draw with Direct2D on `target`, the one
    /// the layout is drawn on (DirectWrite does not hand an inline object
    /// its target); parts without a color of their own take the brush set
    /// as the range's drawing effect, if any, else `brush` (the text's).
    void apply(IDWriteTextLayout *layout, UINT32 position, ID2D1RenderTarget *target, ID2D1Brush *brush) const {
        ComPtr<IDWriteTextLayout1> spacing;
        detail::check(layout->QueryInterface(IID_PPV_ARGS(&spacing)), "IDWriteTextLayout1");
        for (size_t i = 0; i < pieces_.size(); i++) {
            const Item &p = pieces_[i];
            UINT32 at = position + offsets_[i];
            auto *b = new Box(p.formula, size_, p.mark, i == 0 ? alt_ : std::string(), p.advance, p.inset, layout, at,
                              target, brush);
            HRESULT hr = layout->SetInlineObject(b, {at, 1});
            b->Release();
            detail::check(hr, "SetInlineObject");
            if (p.space > 0) {
                // The space after it is exactly `glue` wide: its trailing
                // spacing takes away any width the font gives it, and the
                // minimum advance puts the glue back.
                detail::check(spacing->SetCharacterSpacing(0, -16 * size_, p.space, {at + 1, 1}),
                              "SetCharacterSpacing");
            } else if (p.spaced) {
                detail::check(spacing->SetCharacterSpacing(0, -16 * size_, 0, {at + 1, 1}), "SetCharacterSpacing");
            }
        }
    }

  private:
    friend class Renderer;
    struct Item {
        Formula formula;
        std::optional<Formula> mark;
        float advance; // DIPs
        float inset;   // DIPs
        float space;   // DIPs, of the character after it
        bool spaced;   // whether that character is a space
    };
    float size_ = 0;
    std::wstring text_;
    std::string alt_;
    std::vector<UINT32> offsets_;
    std::vector<Item> pieces_;
};

/// Renders formulas with one set of options, which the host creates and
/// keeps. It holds the options and the math font, nothing else: the same
/// input gives the same output, whatever was rendered before.
class Renderer {
  public:
    explicit Renderer(IDWriteFactory *factory, Options options = {})
        : options_(std::move(options)), face_(std::make_shared<detail::Face>(factory)) {}

    const Options &options() const { return options_; }

    /// These options with more labels defined (e.g. from Renderer::labels).
    Renderer extend(const std::map<std::string, std::string> &labels) const {
        Renderer out = *this;
        for (const auto &[k, v] : labels) {
            out.options_.labels[k] = v;
        }
        return out;
    }

    /// The math font's face, to draw its glyph ids.
    IDWriteFontFace *face() const { return face_->face(); }

    /// A collection holding the math font, family "NewComputerModern Math":
    /// e.g. to set text in the formulas' face (Computer Modern), as LaTeX
    /// does.
    IDWriteFontCollection *collection() const { return face_->collection(); }

    /// Lays `latex` (UTF-8) out, in-line or displayed; a display wider than
    /// `width` em (if > 0) is broken or scaled, per `options().overflow`.
    Formula formula(std::string_view latex, bool display = false, float width = 0) const {
        Native n(options_, display, width);
        std::string source(latex);
        FcFormula *out = nullptr;
        FcStatus s = fc_render_latex(source.c_str(), &n.options, &out);
        if (s != FC_STATUS_OK) {
            detail::raise(s);
        }
        return own(out);
    }

    /// `formula`, and with the noerrors package a formula with an error is
    /// laid out as its source, red on yellow, with its error.
    Outcome recover(std::string_view latex, bool display = false, float width = 0) const {
        Native n(options_, display, width);
        std::string source(latex);
        FcFormula *out = nullptr;
        FcStatus s = fc_render_latex_recover(source.c_str(), &n.options, &out);
        if (s == FC_STATUS_OK) {
            return Outcome{own(out), std::nullopt};
        }
        if (s == FC_STATUS_RECOVERED) {
            std::string error = detail::message();
            return Outcome{own(out), std::move(error)};
        }
        detail::raise(s);
    }

    /// An in-line formula cut where TeX allows a line break, for the text
    /// layout to wrap.
    std::vector<Piece> pieces(std::string_view latex) const {
        Native n(options_, false, 0);
        std::string source(latex);
        FcSegments *segments = nullptr;
        FcStatus s = fc_render_latex_segments(source.c_str(), &n.options, &segments);
        if (s != FC_STATUS_OK) {
            detail::raise(s);
        }
        std::shared_ptr<const void> owner(segments, [](const void *p) { fc_segments_free((FcSegments *)p); });
        std::vector<Piece> out;
        for (size_t i = 0, count = fc_segments_count(segments); i < count; i++) {
            Piece p{Formula(owner, fc_segments_formula(segments, i), face_), fc_segments_penalty(segments, i),
                    fc_segments_glue_after(segments, i), std::nullopt};
            if (const FcFormula *mark = fc_segments_pre_break(segments, i)) {
                p.discretionary = Formula(owner, mark, face_);
            }
            out.push_back(std::move(p));
        }
        return out;
    }

    /// A page's formulas in order (UTF-8 LaTeX, displayed or not), displays
    /// `width` em wide: numbers continue from one to the next and `\ref`
    /// sees every `\label`, even a later one.
    std::vector<Outcome> document(const std::vector<std::pair<std::string, bool>> &formulas, float width = 0) const {
        Native n(options_, false, width);
        std::vector<const char *> sources;
        std::vector<FcStyle> styles;
        for (const auto &[latex, display] : formulas) {
            sources.push_back(latex.c_str());
            styles.push_back(display ? FC_STYLE_DISPLAY : FC_STYLE_TEXT);
        }
        FcDocument *doc = nullptr;
        FcStatus s = fc_render_document(sources.data(), styles.data(), sources.size(), &n.options, &doc);
        if (s != FC_STATUS_OK) {
            detail::raise(s);
        }
        std::shared_ptr<const void> owner(doc, [](const void *p) { fc_document_free((FcDocument *)p); });
        std::vector<Outcome> out;
        for (size_t i = 0; i < formulas.size(); i++) {
            Outcome o;
            if (const FcFormula *f = fc_document_formula(doc, i)) {
                o.formula = Formula(owner, f, face_);
            }
            if (const char *error = fc_document_error(doc, i)) {
                o.error = error;
            }
            out.push_back(std::move(o));
        }
        return out;
    }

    /// The labels the formulas of a document define and what `\ref` shows
    /// for each, for `extend`.
    static std::map<std::string, std::string> labels(const std::vector<Outcome> &outcomes) {
        std::map<std::string, std::string> out;
        for (const Outcome &o : outcomes) {
            if (o.formula) {
                for (const Tag &t : o.formula->tags()) {
                    if (t.label) {
                        out[*t.label] = t.reference;
                    }
                }
            }
        }
        return out;
    }

    /// An in-line formula as a Fragment for text `size` DIPs to the em: one
    /// inline object per piece. With `prelaid`, a formula already laid out
    /// (by `document` or `recover`), it is one object.
    Fragment fragment(std::string_view latex, float size, const Formula *prelaid = nullptr) const {
        std::vector<Piece> pcs =
            prelaid ? std::vector<Piece>{Piece{*prelaid, 10000, 0, std::nullopt}} : this->pieces(latex);
        Fragment out;
        out.size_ = size;
        // U+202A LEFT-TO-RIGHT EMBEDDING and U+202C POP DIRECTIONAL
        // FORMATTING: DirectWrite does not know the isolates (U+2066,
        // U+2069). The word joiner after it keeps the first piece to the
        // embedding (it is a combining mark), not the break before it.
        out.text_ = {detail::embed, detail::joiner};
        out.alt_ = pcs.empty() ? std::string(latex) : pcs.front().formula.alt();
        for (const Piece &p : pcs) {
            out.offsets_.push_back(static_cast<UINT32>(out.text_.size()));
            out.text_ += detail::object;
            // A character's advance stays >= 0, so negative glue
            // (`\kern-0.2em`) narrows the piece's box instead; its ink keeps
            // its width.
            float space = p.penalty > -10000 ? p.glue * size : 0;
            Fragment::Item item{
                p.formula, p.discretionary,       std::max(p.formula.width() * size + std::min(space, 0.0f), 0.0f),
                0,         std::max(space, 0.0f), false};
            if (p.penalty <= -10000) {
                // U+2028 LINE SEPARATOR: a forced break within the paragraph.
                out.text_ += detail::separator;
            } else if (p.penalty < 10000) {
                // A breakable space, `glue` em wide, which a line end drops.
                out.text_ += L' ';
                item.spaced = true;
            } else if (space != 0) {
                // No break here: U+00A0 NO-BREAK SPACE.
                out.text_ += detail::nbsp;
                item.spaced = true;
            } else {
                out.text_ += detail::joiner;
            }
            out.pieces_.push_back(std::move(item));
        }
        out.text_ += detail::pop;
        return out;
    }

    /// A displayed formula as a Fragment of one inline object `width` DIPs
    /// wide (the layout's width): the formula centered in it, or, numbered,
    /// as wide as `width` from its start. Put it on a line of its own.
    Fragment display(std::string_view latex, float size, float width, const Formula *prelaid = nullptr) const {
        Formula f = prelaid ? *prelaid : this->formula(latex, true, width / size);
        float inset = f.tags().empty() ? std::max(0.0f, (width - f.width() * size) / 2) : 0;
        Fragment out;
        out.size_ = size;
        out.text_ = {detail::object};
        out.alt_ = f.alt();
        out.offsets_.push_back(0);
        out.pieces_.push_back(Fragment::Item{f, std::nullopt, std::max(width, f.width() * size), inset, 0, false});
        return out;
    }

  private:
    /// The C options for one call.
    struct Native {
        Native(const Options &o, bool is_display, float max_w) {
            for (const auto &[k, v] : o.labels) {
                labels.push_back({k.c_str(), v.c_str()});
            }
            for (const std::string &p : o.packages) {
                packages.push_back(p.c_str());
            }
            for (const auto &[package, keys] : o.config) {
                for (const auto &[k, v] : keys) {
                    config.push_back({package.c_str(), k.c_str(), v.c_str()});
                }
            }
            options.style = is_display ? FC_STYLE_DISPLAY : FC_STYLE_TEXT;
            options.max_width = max_w;
            options.overflow = o.overflow == Overflow::scale      ? FC_OVERFLOW_SCALE
                               : o.overflow == Overflow::overflow ? FC_OVERFLOW_OVERFLOW
                                                                  : FC_OVERFLOW_LINEBREAK;
            options.tags = o.tags == Numbers::ams   ? FC_TAG_MODE_AMS
                           : o.tags == Numbers::all ? FC_TAG_MODE_ALL
                                                    : FC_TAG_MODE_NONE;
            options.tag_side = o.side == Side::left ? FC_TAG_SIDE_LEFT : FC_TAG_SIDE_RIGHT;
            options.equation_counter = o.counter;
            options.labels = labels.empty() ? nullptr : labels.data();
            options.label_count = labels.size();
            options.packages = packages.empty() ? nullptr : packages.data();
            options.package_count = packages.size();
            options.package_options = config.empty() ? nullptr : config.data();
            options.package_option_count = config.size();
        }
        std::vector<FcLabel> labels;
        std::vector<const char *> packages;
        std::vector<FcPackageOption> config;
        FcRenderOptions options{};
    };

    Formula own(FcFormula *f) const {
        std::shared_ptr<const void> owner(f, [](const void *p) { fc_formula_free((FcFormula *)p); });
        return Formula(owner, f, face_);
    }

    Options options_;
    std::shared_ptr<detail::Face> face_;
};

} // namespace fc

#endif // FORMULA_CORE_HPP
