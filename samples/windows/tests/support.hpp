// What the tests share: a tiny test runner, Direct2D on a WIC bitmap, and
// the formulas a page's layouts placed.
#ifndef SUPPORT_HPP
#define SUPPORT_HPP

#include "../host/host.hpp"

#include <wincodec.h>

#include <cmath>
#include <cstdio>
#include <functional>
#include <string>
#include <vector>

namespace test {

using Microsoft::WRL::ComPtr;

/// The tests, registered by TEST.
std::vector<std::pair<const char *, void (*)()>> &all();

struct Add {
    Add(const char *name, void (*body)()) { all().push_back({name, body}); }
};

#define TEST(name)                                                                                                     \
    static void name();                                                                                                \
    static test::Add add_##name(#name, name);                                                                          \
    static void name()

/// Failed checks of the current run.
int &failures();

void fail(const char *file, int line, const std::string &what);

#define CHECK(condition, what)                                                                                         \
    do {                                                                                                               \
        if (!(condition)) {                                                                                            \
            test::fail(__FILE__, __LINE__, std::string(#condition) + ": " + (what));                                    \
        }                                                                                                              \
    } while (0)

#define CLOSE(a, b, tolerance, what)                                                                                    \
    do {                                                                                                               \
        double a_ = (a), b_ = (b);                                                                                     \
        if (!(std::fabs(a_ - b_) <= (tolerance))) {                                                                    \
            test::fail(__FILE__, __LINE__,                                                                             \
                       std::string(#a " == " #b ": ") + std::to_string(a_) + " vs " + std::to_string(b_) + ": " +     \
                           (what));                                                                                    \
        }                                                                                                              \
    } while (0)

/// samples/document.md, shared by every platform's sample.
std::string markdown();

/// Where the sources are (the goldens are written there).
std::string source(const std::string &path);

/// DirectWrite, Direct2D and WIC.
struct Graphics {
    Graphics();
    ComPtr<IDWriteFactory> write;
    ComPtr<ID2D1Factory> d2d;
    ComPtr<IWICImagingFactory> wic;
};

Graphics &graphics();

/// A 32-bit premultiplied BGRA bitmap and a Direct2D target on it, 96 DPI
/// (one DIP is one pixel).
struct Canvas {
    Canvas(UINT width, UINT height);
    ComPtr<IWICBitmap> bitmap;
    ComPtr<ID2D1RenderTarget> target;
    ComPtr<ID2D1SolidColorBrush> brush(float r, float g, float b, float a = 1);
    std::vector<BYTE> pixels() const;
    UINT width, height;
};

/// The text in the formulas' face, as the sample app sets it.
host::Style style(Canvas &canvas, float size, ID2D1Brush *text, ID2D1Brush *math);

/// A formula's box as a layout placed it: its box, the layout's position
/// of it (DIPs, y down, from the page's top), the baseline of its line and
/// the line's index in the page.
struct Placed {
    fc::Box *box;
    float x, top, width, height;
    float baseline;
    int line;
};

/// Every formula box of the page, in text order; `lines` gets how many
/// lines it has.
std::vector<Placed> boxes(const host::Page &page, int *lines = nullptr);

/// One layout of `text`, `width` wide, in the formulas' face at `size`.
ComPtr<IDWriteTextLayout> layout(const std::wstring &text, float width, float size, bool rtl = false,
                                 DWRITE_WORD_WRAPPING wrapping = DWRITE_WORD_WRAPPING_WRAP);

/// The page of one layout, for boxes().
host::Page page(ComPtr<IDWriteTextLayout> layout, const std::wstring &text);

} // namespace test

#endif
