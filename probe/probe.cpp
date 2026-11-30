// Temporary probe of DirectWrite / Direct2D behavior on Windows (removed before the PR).
#include <windows.h>
#include <d2d1_1.h>
#include <dwrite_3.h>
#include <wincodec.h>
#include <wrl/client.h>
#include <cstdio>
#include <string>
#include <vector>
#include <fstream>
using Microsoft::WRL::ComPtr;

static ComPtr<ID2D1RenderTarget> g_rt;
static ComPtr<IDWriteFontFace> g_face;

struct Obj : IDWriteInlineObject {
    ULONG ref = 1;
    float w, a, d;
    DWRITE_BREAK_CONDITION before = DWRITE_BREAK_CONDITION_NEUTRAL, after = DWRITE_BREAK_CONDITION_NEUTRAL;
    bool verbose = false;
    Obj(float w, float a, float d) : w(w), a(a), d(d) {}
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID iid, void **out) override {
        if (iid == __uuidof(IUnknown) || iid == __uuidof(IDWriteInlineObject)) {
            *out = static_cast<IDWriteInlineObject *>(this);
            AddRef();
            return S_OK;
        }
        *out = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return ++ref; }
    ULONG STDMETHODCALLTYPE Release() override {
        ULONG r = --ref;
        if (!r) delete this;
        return r;
    }
    HRESULT STDMETHODCALLTYPE Draw(void *ctx, IDWriteTextRenderer *r, FLOAT x, FLOAT y, BOOL side, BOOL rtl,
                                   IUnknown *effect) override {
        if (!verbose) return S_OK;
        printf("draw ctx=%p renderer=%p rt=%p x=%g y=%g sideways=%d rtl=%d effect=%p\n", ctx, (void *)r,
               (void *)g_rt.Get(), x, y, side, rtl, (void *)effect);
        ComPtr<ID2D1RenderTarget> t;
        printf("  QI renderer ID2D1RenderTarget: %08lx\n", (unsigned long)r->QueryInterface(IID_PPV_ARGS(&t)));
        ComPtr<ID2D1DeviceContext> dc;
        printf("  QI renderer ID2D1DeviceContext: %08lx\n", (unsigned long)r->QueryInterface(IID_PPV_ARGS(&dc)));
        ComPtr<IDWriteTextRenderer1> r1;
        printf("  QI renderer IDWriteTextRenderer1: %08lx\n", (unsigned long)r->QueryInterface(IID_PPV_ARGS(&r1)));
        if (ctx) {
            printf("  ctx == rt: %d\n", ctx == (void *)g_rt.Get());
        }
        if (effect) {
            ComPtr<ID2D1Brush> b;
            printf("  QI effect brush: %08lx\n", (unsigned long)effect->QueryInterface(IID_PPV_ARGS(&b)));
        }
        DWRITE_MATRIX m;
        FLOAT ppd = 0;
        BOOL dis = 0;
        printf("  transform %08lx", (unsigned long)r->GetCurrentTransform(ctx, &m));
        printf(" [%g %g %g %g %g %g]", m.m11, m.m12, m.m21, m.m22, m.dx, m.dy);
        r->GetPixelsPerDip(ctx, &ppd);
        r->IsPixelSnappingDisabled(ctx, &dis);
        printf(" ppd %g snapdisabled %d\n", ppd, dis);
        if (g_face) {
            UINT16 id = 100;
            FLOAT adv = 0;
            DWRITE_GLYPH_OFFSET off = {};
            DWRITE_GLYPH_RUN run = {g_face.Get(), 20, 1, &id, &adv, &off, FALSE, 0};
            printf("  renderer DrawGlyphRun: %08lx\n",
                   (unsigned long)r->DrawGlyphRun(ctx, x, y + a, DWRITE_MEASURING_MODE_NATURAL, &run, nullptr, effect));
            DWRITE_UNDERLINE u = {w, 2, 1, 4, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT, DWRITE_FLOW_DIRECTION_TOP_TO_BOTTOM, nullptr, DWRITE_MEASURING_MODE_NATURAL};
            printf("  renderer DrawUnderline: %08lx\n", (unsigned long)r->DrawUnderline(ctx, x, y + a, &u, effect));
        }
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetMetrics(DWRITE_INLINE_OBJECT_METRICS *m) override {
        *m = {w, a + d, a, FALSE};
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetOverhangMetrics(DWRITE_OVERHANG_METRICS *o) override {
        *o = {};
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetBreakConditions(DWRITE_BREAK_CONDITION *b, DWRITE_BREAK_CONDITION *af) override {
        *b = before;
        *af = after;
        return S_OK;
    }
};

static ComPtr<IDWriteFactory5> dw;
static ComPtr<IDWriteTextFormat> fmt;

static void lines(const char *name, const std::wstring &text, float width, float objw,
                  std::vector<std::pair<UINT32, float>> spacing = {}, bool rtl = false) {
    ComPtr<IDWriteTextLayout> layout;
    dw->CreateTextLayout(text.c_str(), (UINT32)text.size(), fmt.Get(), width, 1000, &layout);
    if (rtl) layout->SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
    ComPtr<IDWriteTextLayout1> l1;
    layout.As(&l1);
    for (auto &s : spacing) {
        HRESULT h = l1->SetCharacterSpacing(0, s.second, 0, {s.first, 1});
        if (FAILED(h)) printf("  spacing %u %g failed %08lx\n", s.first, s.second, (unsigned long)h);
    }
    std::vector<UINT32> objs;
    for (UINT32 i = 0; i < text.size(); i++)
        if (text[i] == 0xFFFC) {
            Obj *o = new Obj(objw, 14, 4);
            layout->SetInlineObject(o, {i, 1});
            o->Release();
            objs.push_back(i);
        }
    UINT32 n = 0;
    layout->GetLineMetrics(nullptr, 0, &n);
    std::vector<DWRITE_LINE_METRICS> lm(n);
    layout->GetLineMetrics(lm.data(), n, &n);
    printf("%s (width %g): %u lines:", name, width, n);
    for (auto &l : lm)
        printf(" [len %u ws %u nl %u h %g base %g]", l.length, l.trailingWhitespaceLength, l.newlineLength, l.height,
               l.baseline);
    printf("\n  objs:");
    for (UINT32 p : objs) {
        float x, y;
        DWRITE_HIT_TEST_METRICS hm;
        layout->HitTestTextPosition(p, FALSE, &x, &y, &hm);
        printf(" %u@(%g,%g w%g h%g top%g)", p, x, y, hm.width, hm.height, hm.top);
    }
    printf("\n");
}

int main(int argc, char **argv) {
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory5), (IUnknown **)dw.GetAddressOf());
    printf("dwrite5 %p\n", (void *)dw.Get());
    dw->CreateTextFormat(L"Segoe UI", nullptr, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                         DWRITE_FONT_STRETCH_NORMAL, 20, L"en-us", &fmt);
    // the math font from memory
    if (argc > 1) {
        std::ifstream f(argv[1], std::ios::binary);
        std::vector<char> bytes((std::istreambuf_iterator<char>(f)), {});
        ComPtr<IDWriteInMemoryFontFileLoader> loader;
        printf("loader %08lx\n", (unsigned long)dw->CreateInMemoryFontFileLoader(&loader));
        printf("register %08lx\n", (unsigned long)dw->RegisterFontFileLoader(loader.Get()));
        ComPtr<IDWriteFontFile> file;
        printf("ref %08lx\n", (unsigned long)loader->CreateInMemoryFontFileReference(dw.Get(), bytes.data(), (UINT32)bytes.size(), nullptr, &file));
        BOOL ok;
        DWRITE_FONT_FILE_TYPE ft;
        DWRITE_FONT_FACE_TYPE fc;
        UINT32 nf;
        file->Analyze(&ok, &ft, &fc, &nf);
        printf("analyze ok %d file %d face %d n %u\n", ok, ft, fc, nf);
        IDWriteFontFile *files[] = {file.Get()};
        printf("face %08lx\n", (unsigned long)dw->CreateFontFace(fc, 1, files, 0, DWRITE_FONT_SIMULATIONS_NONE, &g_face));
        DWRITE_FONT_METRICS fm;
        g_face->GetMetrics(&fm);
        printf("upem %u asc %u desc %u\n", fm.designUnitsPerEm, fm.ascent, fm.descent);
    }
    // D2D over WIC
    ComPtr<ID2D1Factory1> d2;
    D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, __uuidof(ID2D1Factory1), nullptr, (void **)d2.GetAddressOf());
    ComPtr<IWICImagingFactory> wic;
    CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&wic));
    ComPtr<IWICBitmap> bmp;
    wic->CreateBitmap(200, 100, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad, &bmp);
    D2D1_RENDER_TARGET_PROPERTIES props = D2D1::RenderTargetProperties();
    printf("wic rt %08lx\n", (unsigned long)d2->CreateWicBitmapRenderTarget(bmp.Get(), props, &g_rt));
    {
        std::wstring t = L"ab￼cd";
        ComPtr<IDWriteTextLayout> layout;
        dw->CreateTextLayout(t.c_str(), (UINT32)t.size(), fmt.Get(), 200, 100, &layout);
        Obj *o = new Obj(30, 14, 4);
        o->verbose = true;
        layout->SetInlineObject(o, {2, 1});
        ComPtr<ID2D1SolidColorBrush> brush, red;
        g_rt->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0), &brush);
        g_rt->CreateSolidColorBrush(D2D1::ColorF(1, 0, 0), &red);
        g_rt->BeginDraw();
        g_rt->SetTransform(D2D1::Matrix3x2F::Translation(5, 7));
        printf("-- DrawTextLayout plain\n");
        g_rt->DrawTextLayout({10, 20}, layout.Get(), brush.Get());
        layout->SetDrawingEffect(red.Get(), {2, 1});
        printf("-- DrawTextLayout with effect\n");
        g_rt->DrawTextLayout({10, 20}, layout.Get(), brush.Get());
        printf("end %08lx\n", (unsigned long)g_rt->EndDraw());
        o->Release();
    }
    printf("brush %p\n", nullptr);
    // line breaking
    const wchar_t LRI = 0x2066, PDI = 0x2069, WJ = 0x2060, NB = 0xA0, OBJ = 0xFFFC, LS = 0x2028;
    std::wstring f3 = std::wstring(L"aaa ") + LRI + WJ + OBJ + L' ' + OBJ + L' ' + OBJ + WJ + PDI + L" bbb";
    for (float w : {400.f, 120.f, 90.f, 60.f}) lines("spaces", f3, w, 40);
    std::wstring nb = std::wstring(L"aaa ") + LRI + WJ + OBJ + NB + OBJ + WJ + OBJ + WJ + PDI + L" bbb";
    for (float w : {400.f, 90.f, 60.f}) lines("nbsp/wj", nb, w, 40);
    std::wstring bare = std::wstring(L"aaa ") + OBJ + OBJ + OBJ + L" bbb";
    for (float w : {400.f, 90.f}) lines("bare neutral", bare, w, 40);
    std::wstring ls = std::wstring(L"aaa ") + LRI + WJ + OBJ + LS + OBJ + WJ + PDI + L" bbb";
    lines("ls", ls, 400, 40);
    std::wstring tail = std::wstring(L"aaa ") + LRI + WJ + OBJ + LS + WJ + PDI + L" bbb";
    lines("ls at end", tail, 400, 40);
    std::wstring th = std::wstring(L"x ") + LRI + WJ + OBJ + WJ + PDI + L"th";
    for (float w : {400.f, 50.f, 30.f}) lines("th", th, w, 40);
    std::wstring two = std::wstring(L"") + OBJ + L' ' + OBJ;
    lines("space +7", two, 400, 40, {{1, 7.f}});
    lines("space -2", two, 400, 40, {{1, -2.f}});
    lines("space -20", two, 400, 40, {{1, -20.f}});
    lines("space plain", two, 400, 40);
    // does a spaced-out trailing space count for fit?
    lines("fit 80 +30", two, 81, 40, {{1, 30.f}});
    lines("fit 81 nbsp", std::wstring() + OBJ + NB + OBJ, 81, 40, {{1, 30.f}});
    std::wstring heb = std::wstring(L"הנוסחה ") + LRI + WJ + OBJ + L' ' + OBJ + L' ' + OBJ + WJ + PDI + L" באמצע";
    lines("rtl", heb, 400, 40, {}, true);
    std::wstring heb2 = std::wstring(L"הנוסחה ") + OBJ + L' ' + OBJ + L' ' + OBJ + L" באמצע";
    lines("rtl no isolate", heb2, 400, 40, {}, true);
    return 0;
}
