// Pixels, with a tolerance for anti-aliasing: what formula-core draws, and
// where DirectWrite put it. The text itself is drawn clear: its glyphs
// come from the system's rasterizer, while the formulas are drawn by
// formula-core. The goldens are per OS (the runner pins its version);
// FORMULA_CORE_UPDATE_SNAPSHOTS=1 rewrites them, and a missing one is
// written and printed (base64) to the log, and fails.
#include "support.hpp"

#include <cstdlib>
#include <fstream>

namespace {

std::wstring path(const std::string &name) { return fc::widen(test::source("tests/golden/" + name)); }

std::vector<BYTE> encode(test::Canvas &canvas) {
    auto &wic = test::graphics().wic;
    test::ComPtr<IStream> stream;
    CreateStreamOnHGlobal(nullptr, TRUE, &stream);
    test::ComPtr<IWICBitmapEncoder> encoder;
    wic->CreateEncoder(GUID_ContainerFormatPng, nullptr, &encoder);
    encoder->Initialize(stream.Get(), WICBitmapEncoderNoCache);
    test::ComPtr<IWICBitmapFrameEncode> frame;
    encoder->CreateNewFrame(&frame, nullptr);
    frame->Initialize(nullptr);
    frame->WriteSource(canvas.bitmap.Get(), nullptr);
    frame->Commit();
    encoder->Commit();
    HGLOBAL memory;
    GetHGlobalFromStream(stream.Get(), &memory);
    STATSTG stat;
    stream->Stat(&stat, STATFLAG_NONAME);
    std::vector<BYTE> out(size_t(stat.cbSize.QuadPart));
    void *data = GlobalLock(memory);
    memcpy(out.data(), data, out.size());
    GlobalUnlock(memory);
    return out;
}

/// The golden's pixels (premultiplied BGRA), or false if there is none.
bool decode(const std::wstring &file, UINT &width, UINT &height, std::vector<BYTE> &pixels) {
    auto &wic = test::graphics().wic;
    test::ComPtr<IWICBitmapDecoder> decoder;
    if (FAILED(wic->CreateDecoderFromFilename(file.c_str(), nullptr, GENERIC_READ, WICDecodeMetadataCacheOnLoad,
                                              &decoder))) {
        return false;
    }
    test::ComPtr<IWICBitmapFrameDecode> frame;
    decoder->GetFrame(0, &frame);
    test::ComPtr<IWICFormatConverter> converter;
    wic->CreateFormatConverter(&converter);
    converter->Initialize(frame.Get(), GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, nullptr, 0,
                          WICBitmapPaletteTypeCustom);
    converter->GetSize(&width, &height);
    pixels.resize(size_t(width) * height * 4);
    return SUCCEEDED(converter->CopyPixels(nullptr, width * 4, UINT(pixels.size()), pixels.data()));
}

/// Prints a PNG to the log as base64 in numbered lines, so that a run's
/// output can be turned back into the file.
void dump(const std::vector<BYTE> &png, const std::string &name) {
    static const char digits[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string text;
    for (size_t i = 0; i < png.size(); i += 3) {
        uint32_t v = uint32_t(png[i]) << 16;
        if (i + 1 < png.size()) {
            v |= uint32_t(png[i + 1]) << 8;
        }
        if (i + 2 < png.size()) {
            v |= png[i + 2];
        }
        text += digits[(v >> 18) & 63];
        text += digits[(v >> 12) & 63];
        text += i + 1 < png.size() ? digits[(v >> 6) & 63] : '=';
        text += i + 2 < png.size() ? digits[v & 63] : '=';
    }
    size_t n = 0;
    for (size_t at = 0; at < text.size(); at += 1000, n++) {
        std::fprintf(stderr, "png %s %zu %s\n", name.c_str(), n, text.substr(at, 1000).c_str());
    }
    std::fprintf(stderr, "png %s done %zu\n", name.c_str(), n);
}

void compare(test::Canvas &canvas, const std::string &name) {
    std::vector<BYTE> png = encode(canvas);
    bool update = std::getenv("FORMULA_CORE_UPDATE_SNAPSHOTS") != nullptr;
    UINT w = 0, h = 0;
    std::vector<BYTE> golden;
    if (update || !decode(path(name), w, h, golden)) {
        std::ofstream(test::source("tests/golden/" + name), std::ios::binary)
            .write(reinterpret_cast<const char *>(png.data()), png.size());
        dump(png, name);
        CHECK(update, name + ": no golden; wrote it (and printed it above)");
        return;
    }
    CHECK(w == canvas.width && h == canvas.height, name + ": " + std::to_string(canvas.width) + "x" +
                                                       std::to_string(canvas.height) + ", golden " + std::to_string(w) +
                                                       "x" + std::to_string(h));
    if (w != canvas.width || h != canvas.height) {
        dump(png, "actual-" + name);
        return;
    }
    std::vector<BYTE> actual = canvas.pixels();
    size_t different = 0;
    for (size_t i = 0; i < actual.size(); i += 4) {
        int d = 0;
        for (int c = 0; c < 4; c++) {
            d = std::max(d, std::abs(int(actual[i + c]) - int(golden[i + c])));
        }
        different += d > 51 ? 1 : 0; // 0.2
    }
    double ratio = double(different) / (double(w) * h);
    if (ratio > 0.002) {
        dump(png, "actual-" + name);
    }
    CHECK(ratio <= 0.002, name + ": " + std::to_string(different) + " pixels differ");
}

void snapshot(const std::string &scheme, D2D1_COLOR_F background, D2D1_COLOR_F ink) {
    float width = 600;
    test::Canvas probe(8, 8);
    auto clear = probe.brush(0, 0, 0, 0);
    // Lay it out once for its height, then draw it on a canvas that tall.
    host::Page measured = host::render(test::graphics().write.Get(), test::markdown(),
                                       test::style(probe, 18, clear.Get(), clear.Get()), width);
    test::Canvas canvas(UINT(width) + 32, UINT(std::ceil(measured.height)) + 32);
    auto text = canvas.brush(0, 0, 0, 0);
    auto math = canvas.brush(ink.r, ink.g, ink.b, ink.a);
    host::Page page = host::render(test::graphics().write.Get(), test::markdown(),
                                   test::style(canvas, 18, text.Get(), math.Get()), width);
    canvas.target->BeginDraw();
    canvas.target->Clear(background);
    page.draw(canvas.target.Get(), {16, 16}, text.Get());
    HRESULT hr = canvas.target->EndDraw();
    CHECK(SUCCEEDED(hr), "EndDraw");
    compare(canvas, "document-windows-" + scheme + ".png");
}

} // namespace

TEST(snapshot_light) { snapshot("light", D2D1::ColorF(1, 1, 1), D2D1::ColorF(0, 0, 0)); }

TEST(snapshot_dark) { snapshot("dark", D2D1::ColorF(0.118f, 0.118f, 0.118f), D2D1::ColorF(1, 1, 1)); }
