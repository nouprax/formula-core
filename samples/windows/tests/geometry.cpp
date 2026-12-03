// Geometry, exact: every formula sits on its line's baseline, its box is
// the core's metrics times the font size, and lines wrap only between
// pieces.
#include "support.hpp"

namespace {

const float points = 18;

std::string where(const fc::Box *b, float width) { return b->formula().alt() + " at " + std::to_string(int(width)); }

/// Text before, the fragment of `latex`, text after: its layout, `width`
/// wide, and the fragment's pieces.
struct Line {
    Line(const std::wstring &before, const std::string &latex, const std::wstring &after, float width,
         DWRITE_WORD_WRAPPING wrapping = DWRITE_WORD_WRAPPING_WHOLE_WORD, bool rtl = false)
        : canvas(8, 8), math(test::graphics().write.Get()), pieces(math.pieces(latex)) {
        fc::Fragment f = math.fragment(latex, points);
        text = before + f.text() + after;
        layout = test::layout(text, width, points, rtl, wrapping);
        brush = canvas.brush(0, 0, 0);
        f.apply(layout.Get(), UINT32(before.size()), canvas.target.Get(), brush.Get());
        boxes = test::boxes(test::page(layout, text), &lines);
    }
    test::Canvas canvas;
    fc::Renderer math;
    std::vector<fc::Piece> pieces;
    std::wstring text;
    test::ComPtr<IDWriteTextLayout> layout;
    test::ComPtr<ID2D1SolidColorBrush> brush;
    std::vector<test::Placed> boxes;
    int lines = 0;
};

} // namespace

TEST(boxes_sit_on_the_baseline) {
    std::string markdown = test::markdown();
    for (float width : {600.0f, 430.0f, 310.0f}) {
        test::Canvas canvas(8, 8);
        auto black = canvas.brush(0, 0, 0);
        host::Page page = host::render(test::graphics().write.Get(), markdown,
                                       test::style(canvas, points, black.Get(), black.Get()), width);
        std::vector<test::Placed> boxes = test::boxes(page);
        CHECK(boxes.size() > 40, std::to_string(boxes.size()) + " boxes at " + std::to_string(int(width)));
        bool wrapped = false;
        int displays = 0;
        for (size_t i = 0; i < boxes.size(); i++) {
            const test::Placed &b = boxes[i];
            const fc::Formula &f = b.box->formula();
            std::string what = where(b.box, width);
            // The em of the text around it: a heading's is larger.
            float em = b.box->size();
            CHECK(em >= points, what);
            if (b.box->inset() > 0 || !f.tags().empty()) {
                // A display: as wide as the page, the formula centered, or,
                // numbered, from the start.
                displays++;
                CLOSE(b.width, width, 0.01, what);
                if (f.tags().empty()) {
                    CLOSE(b.box->inset(), (width - f.width() * em) / 2, 0.01, what);
                }
            } else {
                CLOSE(b.width, f.width() * em, 0.01, what);
            }
            CLOSE(b.height, (f.ascent() + f.descent()) * em, 0.01, what);
            CLOSE(b.top + f.ascent() * em, b.baseline, 0.5, what);
            if (i > 0 && boxes[i - 1].box->formula().alt() == f.alt() && boxes[i - 1].line != b.line) {
                wrapped = true;
            }
        }
        CHECK(displays >= 2, std::to_string(displays) + " displays");
        if (width < 400) {
            CHECK(wrapped, "a long formula wraps at " + std::to_string(int(width)));
        }
    }
}

// Pieces joined without a break (penalty 10000) stay on one line, and on
// one line the gap between pieces is their glue.
TEST(pieces_wrap_only_at_breaks) {
    std::string latex = "f(x) = a_0 + a_1 x + a_2 x^2 + a_3 x^3 + a_4 x^4 + a_5 x^5";
    for (float width : {500.0f, 300.0f, 200.0f, 120.0f}) {
        Line l(L"Text before ", latex, L", and text after.", width);
        CHECK(l.boxes.size() == l.pieces.size(), "boxes");
        if (l.boxes.size() != l.pieces.size()) {
            continue;
        }
        for (size_t i = 1; i < l.boxes.size(); i++) {
            std::string what = "piece " + std::to_string(i) + " at " + std::to_string(int(width));
            if (l.boxes[i].line == l.boxes[i - 1].line) {
                float gap = l.boxes[i].x - (l.boxes[i - 1].x + l.boxes[i - 1].width);
                CLOSE(gap, l.pieces[i - 1].glue * points, 0.05, what);
            }
            if (l.pieces[i - 1].penalty >= 10000) {
                CHECK(l.boxes[i].line == l.boxes[i - 1].line, what + " wrapped");
            }
        }
    }
}

// The × of a \* shows exactly where the line breaks after its piece.
TEST(discretionary_shows_at_a_break) {
    std::string latex = "(a + b)\\*(c + d)\\*(e + f)\\*(g + h)\\*(i + j)\\*(k + l)";
    int broke = 0;
    for (float width = 420; width >= 120; width -= 7) {
        Line l(L"A discretionary times shows at a break: ", latex, L"", width);
        CHECK(l.boxes.size() == l.pieces.size(), "boxes");
        if (l.boxes.size() != l.pieces.size()) {
            continue;
        }
        for (size_t i = 0; i + 1 < l.boxes.size(); i++) {
            std::string what = "piece " + std::to_string(i) + " at " + std::to_string(int(width));
            bool split = l.boxes[i + 1].line != l.boxes[i].line;
            CHECK(l.boxes[i].box->broken() == (split && l.pieces[i].discretionary.has_value()), what);
            broke += split && l.pieces[i].discretionary ? 1 : 0;
            if (!split) {
                float gap = l.boxes[i + 1].x - (l.boxes[i].x + l.boxes[i].width);
                CLOSE(gap, l.pieces[i].glue * points, 0.05, what);
            }
        }
        // The last piece ends the paragraph: no break there.
        CHECK(!l.boxes.back().box->broken(), "last piece at " + std::to_string(int(width)));
    }
    CHECK(broke > 0, "no line broke at a \\*");
}

// Negative glue between pieces (an explicit kern at a break) still pulls
// the next piece back on one line.
TEST(negative_glue) {
    std::string latex = "a\\allowbreak\\kern-0.2em b";
    Line l(L"", latex, L"", 500);
    size_t i = 0;
    while (i < l.pieces.size() && l.pieces[i].glue >= 0) {
        i++;
    }
    CHECK(i + 1 < l.pieces.size(), "a piece with negative glue");
    CHECK(l.boxes.size() == l.pieces.size(), "boxes");
    if (i + 1 < l.boxes.size()) {
        float advance = l.boxes[i + 1].x - l.boxes[i].x;
        CLOSE(advance, (l.pieces[i].formula.width() + l.pieces[i].glue) * points, 0.05, "advance");
    }
}

// In right-to-left text a formula still reads left to right.
TEST(right_to_left) {
    Line l(L"הנוסחה ", "a + b = c", L" באמצע", 500, DWRITE_WORD_WRAPPING_WRAP, true);
    CHECK(l.boxes.size() == 3, std::to_string(l.boxes.size()) + " boxes");
    for (size_t i = 1; i < l.boxes.size(); i++) {
        CHECK(l.boxes[i].x > l.boxes[i - 1].x, "piece " + std::to_string(i) + " is left of the one before");
    }
}

// A final \\ breaks the text after the formula.
TEST(final_break) {
    Line l(L"one ", "z = 3 \\\\", L"two", 500);
    CHECK(l.lines == 2, std::to_string(l.lines) + " lines");
}

// Drawn by glyph id or as the outline, a formula covers the same pixels.
TEST(glyphs_match_outlines) {
    fc::Renderer math(test::graphics().write.Get());
    fc::Formula f = math.formula("\\int_0^1 \\frac{\\sqrt{x}}{1 + x^2}\\,dx = \\cancel{y}", true);
    float em = 40;
    UINT w = UINT(std::ceil((f.end() - f.start()) * em)) + 8;
    UINT h = UINT(std::ceil((f.ascent() + f.descent()) * em)) + 8;
    D2D1_POINT_2F origin{4 - f.start() * em, 4 + f.ascent() * em};
    test::Canvas a(w, h), b(w, h);
    auto ink = a.brush(0, 0, 0);
    // Glyphs as shapes are drawn: gray, no gamma, no added contrast.
    test::ComPtr<IDWriteRenderingParams> plain;
    test::graphics().write->CreateCustomRenderingParams(1.0f, 0.0f, 0.0f, DWRITE_PIXEL_GEOMETRY_FLAT,
                                                        DWRITE_RENDERING_MODE_OUTLINE, &plain);
    a.target->SetTextRenderingParams(plain.Get());
    a.target->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    a.target->BeginDraw();
    f.draw(a.target.Get(), origin, em, ink.Get());
    a.target->EndDraw();
    auto path = f.path(test::graphics().d2d.Get(), em);
    auto fill = b.brush(0, 0, 0);
    b.target->BeginDraw();
    b.target->SetTransform(D2D1::Matrix3x2F::Translation(origin.x, origin.y));
    b.target->FillGeometry(path.Get(), fill.Get());
    b.target->EndDraw();
    std::vector<BYTE> pa = a.pixels(), pb = b.pixels();
    // Rasterized as text or as a shape, the edges differ: every pixel more
    // than half covered in one is within a pixel of one in the other.
    auto covered = [&](const std::vector<BYTE> &p, int x, int y) {
        return x >= 0 && y >= 0 && x < int(w) && y < int(h) && p[(size_t(y) * w + x) * 4 + 3] > 128;
    };
    auto around = [&](const std::vector<BYTE> &p, int x, int y) {
        for (int dy = -1; dy <= 1; dy++) {
            for (int dx = -1; dx <= 1; dx++) {
                if (covered(p, x + dx, y + dy)) {
                    return true;
                }
            }
        }
        return false;
    };
    size_t solid = 0, stray = 0;
    for (int y = 0; y < int(h); y++) {
        for (int x = 0; x < int(w); x++) {
            solid += covered(pa, x, y) ? 1 : 0;
            stray += (covered(pa, x, y) && !around(pb, x, y)) || (covered(pb, x, y) && !around(pa, x, y)) ? 1 : 0;
        }
    }
    CHECK(solid > 0, "glyphs drew nothing");
    CHECK(stray == 0, std::to_string(stray) + " pixels are more than a pixel away");
}

TEST(session_incremental_and_queries) {
    fc::Renderer math(test::graphics().write.Get());
    fc::Session session = fc::Session::source("\\frac{a + b}{c + d}", true);
    FcBounds b0 = session.bounds();
    CHECK(b0.width > 0 && b0.ascent > 0 && b0.descent > 0, "session bounds");
    auto [cmds0, count0] = session.tape();
    CHECK(cmds0 != nullptr && count0 >= 5, "session tape");

    session.edit(6, 7, "x_1");
    FcStepStats st = session.stats();
    CHECK(st.frame_hits >= 1, "incremental frame reuse");

    FcCaretBox caret = session.caret(6, false);
    CHECK(caret.scale > 0, "caret scale");
    FcHitOutcome hit = session.hit(caret.u + 1000, caret.v_base + 4000);
    CHECK(hit.utf8_offset <= 22, "hit test offset");
    std::vector<FcRectBox> sel = session.selection(6, 9);
    CHECK(!sel.empty(), "selection rects");

    test::Canvas canvas(160, 80);
    auto ink = canvas.brush(0, 0, 0);
    canvas.target->BeginDraw();
    session.draw(canvas.target.Get(), math.face(), {12, 44}, 24, ink.Get());
    CHECK(SUCCEEDED(canvas.target->EndDraw()), "session draw");
}
