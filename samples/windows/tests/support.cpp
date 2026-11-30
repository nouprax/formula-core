#include "support.hpp"

#include <fstream>
#include <sstream>

namespace test {

std::vector<std::pair<const char *, void (*)()>> &all() {
    static std::vector<std::pair<const char *, void (*)()>> tests;
    return tests;
}

int &failures() {
    static int n = 0;
    return n;
}

void fail(const char *file, int line, const std::string &what) {
    failures()++;
    std::fprintf(stderr, "%s:%d: %s\n", file, line, what.c_str());
}

std::string source(const std::string &path) { return std::string(SAMPLE_DIR) + "/" + path; }

std::string markdown() {
    std::ifstream in(source("../document.md"), std::ios::binary);
    std::stringstream s;
    s << in.rdbuf();
    return s.str();
}

static void check(HRESULT hr, const char *what) {
    if (FAILED(hr)) {
        throw fc::Error(FC_STATUS_OK, what);
    }
}

Graphics::Graphics() {
    check(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
                              reinterpret_cast<IUnknown **>(write.GetAddressOf())),
          "DWriteCreateFactory");
    check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, d2d.GetAddressOf()), "D2D1CreateFactory");
    check(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&wic)),
          "WICImagingFactory");
}

Graphics &graphics() {
    static Graphics g;
    return g;
}

Canvas::Canvas(UINT w, UINT h) : width(w), height(h) {
    check(graphics().wic->CreateBitmap(w, h, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad, &bitmap),
          "CreateBitmap");
    D2D1_RENDER_TARGET_PROPERTIES props = D2D1::RenderTargetProperties(
        D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED),
        96, 96);
    check(graphics().d2d->CreateWicBitmapRenderTarget(bitmap.Get(), props, &target), "CreateWicBitmapRenderTarget");
}

ComPtr<ID2D1SolidColorBrush> Canvas::brush(float r, float g, float b, float a) {
    ComPtr<ID2D1SolidColorBrush> out;
    check(target->CreateSolidColorBrush(D2D1::ColorF(r, g, b, a), &out), "CreateSolidColorBrush");
    return out;
}

std::vector<BYTE> Canvas::pixels() const {
    std::vector<BYTE> out(size_t(width) * height * 4);
    WICRect all{0, 0, int(width), int(height)};
    check(bitmap->CopyPixels(&all, width * 4, UINT(out.size()), out.data()), "CopyPixels");
    return out;
}

static fc::Renderer &face() {
    static fc::Renderer r(graphics().write.Get());
    return r;
}

host::Style style(Canvas &canvas, float size, ID2D1Brush *text, ID2D1Brush *math) {
    static ComPtr<ID2D1SolidColorBrush> red;
    host::Style s;
    s.collection = face().collection();
    s.family = L"NewComputerModern Math";
    s.size = size;
    s.target = canvas.target.Get();
    s.text = text;
    s.math = math;
    s.error = text;
    return s;
}

std::vector<Placed> boxes(const host::Page &page, int *lines) {
    std::vector<Placed> out;
    int before = 0;
    for (const host::Paragraph &p : page.paragraphs) {
        UINT32 n = 0;
        p.layout->GetLineMetrics(nullptr, 0, &n);
        std::vector<DWRITE_LINE_METRICS> metrics(n);
        p.layout->GetLineMetrics(metrics.data(), n, &n);
        std::vector<UINT32> starts;
        std::vector<float> baselines;
        UINT32 at = 0;
        float top = 0;
        for (const DWRITE_LINE_METRICS &m : metrics) {
            starts.push_back(at);
            baselines.push_back(p.top + top + m.baseline);
            at += m.length;
            top += m.height;
        }
        for (UINT32 i = 0; i < p.text.size(); i++) {
            if (p.text[i] != 0xFFFC) {
                continue;
            }
            ComPtr<IDWriteInlineObject> object;
            DWRITE_TEXT_RANGE range;
            p.layout->GetInlineObject(i, &object, &range);
            fc::Box *b = fc::box(object.Get());
            if (!b) {
                continue;
            }
            FLOAT x, y;
            DWRITE_HIT_TEST_METRICS m;
            p.layout->HitTestTextPosition(i, FALSE, &x, &y, &m);
            int line = 0;
            while (line + 1 < int(starts.size()) && starts[line + 1] <= i) {
                line++;
            }
            out.push_back({b, m.left, p.top + m.top, m.width, m.height, baselines[line], before + line});
        }
        before += int(n);
    }
    if (lines) {
        *lines = before;
    }
    return out;
}

ComPtr<IDWriteTextLayout> layout(const std::wstring &text, float width, float size, bool rtl,
                                 DWRITE_WORD_WRAPPING wrapping) {
    ComPtr<IDWriteTextFormat> format;
    check(graphics().write->CreateTextFormat(L"NewComputerModern Math", face().collection(), DWRITE_FONT_WEIGHT_NORMAL,
                                             DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, L"en-us",
                                             &format),
          "CreateTextFormat");
    format->SetWordWrapping(wrapping);
    if (rtl) {
        format->SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
    }
    ComPtr<IDWriteTextLayout> out;
    check(graphics().write->CreateTextLayout(text.data(), UINT32(text.size()), format.Get(), width, 1e6f, &out),
          "CreateTextLayout");
    return out;
}

host::Page page(ComPtr<IDWriteTextLayout> layout, const std::wstring &text) {
    host::Page p;
    p.paragraphs.push_back({layout, text, 0});
    return p;
}

} // namespace test

int main() {
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    int failed = 0;
    for (const auto &[name, body] : test::all()) {
        int before = test::failures();
        try {
            body();
        } catch (const std::exception &e) {
            test::fail(name, 0, std::string("exception: ") + e.what());
        }
        bool ok = test::failures() == before;
        std::printf("%s %s\n", ok ? "ok  " : "FAIL", name);
        failed += ok ? 0 : 1;
    }
    std::printf("%d of %zu tests failed\n", failed, test::all().size());
    return failed ? 1 : 0;
}
