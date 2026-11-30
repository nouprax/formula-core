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
static ComPtr<IDWriteFontFace> g_face, g_seg;
static ComPtr<ID2D1Brush> g_other;
static int g_mode = 0; static float g_y = 0;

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
        if (g_mode) {
            UINT16 id = 600; FLOAT adv = 0; DWRITE_GLYPH_OFFSET off = {};
            DWRITE_GLYPH_RUN run = {g_face.Get(), 40, 1, &id, &adv, &off, FALSE, 0};
            WCHAR ch = L'x'; UINT16 cm = 0;
            DWRITE_GLYPH_RUN_DESCRIPTION desc = {L"en-us", &ch, 1, &cm, 0};
            ComPtr<ID2D1SolidColorBrush> b; g_rt->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0), &b);
            if (g_mode == 1) r->DrawGlyphRun(ctx, 10, g_y, DWRITE_MEASURING_MODE_NATURAL, &run, &desc, effect);
            if (g_mode == 2) g_rt->DrawGlyphRun({10, g_y}, &run, b.Get());
            DWRITE_UNDERLINE u = {30, 3, 0, 4, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT, DWRITE_FLOW_DIRECTION_TOP_TO_BOTTOM, nullptr, DWRITE_MEASURING_MODE_NATURAL};
            if (g_mode == 1) r->DrawUnderline(ctx, 60, g_y, &u, effect);
            if (g_mode == 2) g_rt->FillRectangle({60, g_y, 90, g_y + 3}, b.Get());
            return S_OK;
        }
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
            WCHAR ch = L'x';
            UINT16 cm = 0;
            DWRITE_GLYPH_RUN_DESCRIPTION desc = {L"en-us", &ch, 1, &cm, 0};
            printf("  renderer DrawGlyphRun natural: %08lx\n",
                   (unsigned long)r->DrawGlyphRun(ctx, x, y + a, DWRITE_MEASURING_MODE_NATURAL, &run, nullptr, effect));
            printf("  renderer DrawGlyphRun desc: %08lx\n",
                   (unsigned long)r->DrawGlyphRun(ctx, x, y + a, DWRITE_MEASURING_MODE_NATURAL, &run, &desc, effect));
            printf("  renderer DrawGlyphRun gdi: %08lx\n",
                   (unsigned long)r->DrawGlyphRun(ctx, x, y + a, DWRITE_MEASURING_MODE_GDI_CLASSIC, &run, &desc, effect));
            printf("  renderer DrawGlyphRun noeffect: %08lx\n",
                   (unsigned long)r->DrawGlyphRun(ctx, x, y + a, DWRITE_MEASURING_MODE_NATURAL, &run, nullptr, nullptr));
            if (g_seg) {
                DWRITE_GLYPH_RUN s2 = run;
                s2.fontFace = g_seg.Get();
                printf("  renderer DrawGlyphRun segoe: %08lx\n",
                       (unsigned long)r->DrawGlyphRun(ctx, x, y + a, DWRITE_MEASURING_MODE_NATURAL, &s2, &desc, effect));
            }
            ComPtr<IDWriteTextRenderer1> r1;
            if (SUCCEEDED(r->QueryInterface(IID_PPV_ARGS(&r1))))
                printf("  renderer1 DrawGlyphRun: %08lx\n",
                       (unsigned long)r1->DrawGlyphRun(ctx, x, y + a, DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES, DWRITE_MEASURING_MODE_NATURAL, &run, &desc, effect));
            DWRITE_UNDERLINE u = {w, 2, 1, 4, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT, DWRITE_FLOW_DIRECTION_TOP_TO_BOTTOM, nullptr, DWRITE_MEASURING_MODE_NATURAL};
            printf("  renderer DrawUnderline: %08lx\n", (unsigned long)r->DrawUnderline(ctx, x, y + a, &u, effect));
            if (g_other) {
                printf("  renderer DrawGlyphRun foreign brush: %08lx\n",
                       (unsigned long)r->DrawGlyphRun(ctx, x, y + a, DWRITE_MEASURING_MODE_NATURAL, &run, &desc, g_other.Get()));
            }
            ComPtr<ID2D1SolidColorBrush> mine;
            g_rt->CreateSolidColorBrush(D2D1::ColorF(0, 0, 1), &mine);
            g_rt->DrawGlyphRun({x, y + a}, &run, mine.Get());
            g_rt->FillRectangle({x, y, x + 5, y + 5}, mine.Get());
            printf("  direct draw ok\n");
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
        printf(" %u@(%g,%g left%g w%g level%u)", p, x, y, hm.left, hm.width, hm.bidiLevel);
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
        ComPtr<IWICBitmap> b2;
        wic->CreateBitmap(10, 10, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad, &b2);
        ComPtr<ID2D1RenderTarget> other;
        d2->CreateWicBitmapRenderTarget(b2.Get(), props, &other);
        ComPtr<ID2D1SolidColorBrush> ob;
        other->CreateSolidColorBrush(D2D1::ColorF(0, 1, 0), &ob);
        g_other = ob;
        ComPtr<IDWriteFontCollection> sys;
        static_cast<IDWriteFactory*>(dw.Get())->GetSystemFontCollection(&sys);
        UINT32 idx; BOOL ex;
        sys->FindFamilyName(L"Segoe UI", &idx, &ex);
        ComPtr<IDWriteFontFamily> fam; sys->GetFontFamily(idx, &fam);
        ComPtr<IDWriteFont> font; fam->GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, &font);
        font->CreateFontFace(&g_seg);
    }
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
        // pixels: is anything blue or green or black inside the object box?
        WICRect rc = {0, 0, 200, 100};
        std::vector<BYTE> px(200 * 100 * 4);
        bmp->CopyPixels(&rc, 800, (UINT)px.size(), px.data());
        int blue = 0, green = 0, black = 0, reds = 0;
        for (size_t i = 0; i < px.size(); i += 4) {
            BYTE B = px[i], G = px[i + 1], R = px[i + 2], A = px[i + 3];
            if (A > 128 && B > 128 && G < 64 && R < 64) blue++;
            if (A > 128 && G > 128 && B < 64 && R < 64) green++;
            if (A > 128 && R > 128 && G < 64 && B < 64) reds++;
            if (A > 128 && R < 64 && G < 64 && B < 64) black++;
        }
        printf("pixels blue %d green %d red %d black %d\n", blue, green, reds, black);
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
    // spacing via minimum advance
    lines("min 7.3", two, 400, 40, {});
    {
        std::wstring t = two;
        ComPtr<IDWriteTextLayout> layout;
        dw->CreateTextLayout(t.c_str(), 3, fmt.Get(), 400, 100, &layout);
        ComPtr<IDWriteTextLayout1> l1; layout.As(&l1);
        printf("set %08lx\n", (unsigned long)l1->SetCharacterSpacing(0, -1000, 7.3f, {1, 1}));
        Obj *o1 = new Obj(40, 14, 4), *o2 = new Obj(40, 14, 4);
        layout->SetInlineObject(o1, {0, 1}); layout->SetInlineObject(o2, {2, 1});
        float x, y; DWRITE_HIT_TEST_METRICS hm;
        layout->HitTestTextPosition(2, FALSE, &x, &y, &hm);
        printf("min-advance space: next at %g (want 47.3)\n", x);
        layout->HitTestTextPosition(1, FALSE, &x, &y, &hm);
        printf("  space at %g w %g\n", x, hm.width);
        l1->SetCharacterSpacing(0, -1000, 0, {1, 1});
        layout->HitTestTextPosition(2, FALSE, &x, &y, &hm);
        printf("min 0: next at %g (want 40)\n", x);
        l1->SetCharacterSpacing(3, -1000, 7.3f, {1, 1});
        layout->HitTestTextPosition(2, FALSE, &x, &y, &hm);
        printf("leading 3 min 7.3: next at %g\n", x);
        std::wstring nb = std::wstring() + OBJ + NB + OBJ;
        ComPtr<IDWriteTextLayout> l2;
        dw->CreateTextLayout(nb.c_str(), 3, fmt.Get(), 400, 100, &l2);
        ComPtr<IDWriteTextLayout1> l21; l2.As(&l21);
        l21->SetCharacterSpacing(0, -1000, 7.3f, {1, 1});
        l2->SetInlineObject(o1, {0, 1}); l2->SetInlineObject(o2, {2, 1});
        l2->HitTestTextPosition(2, FALSE, &x, &y, &hm);
        printf("min-advance nbsp: next at %g\n", x);
        o1->Release(); o2->Release();
    }
    // snapping: renderer vs direct
    for (float yy : {30.f, 30.25f, 30.5f, 30.75f}) {
        int rows[3][2] = {};
        for (int mode = 1; mode <= 2; mode++) {
            ComPtr<IWICBitmap> b;
            wic->CreateBitmap(100, 60, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad, &b);
            ComPtr<ID2D1RenderTarget> rt;
            d2->CreateWicBitmapRenderTarget(b.Get(), props, &rt);
            g_rt = rt; g_mode = mode; g_y = yy;
            std::wstring t = L"\uFFFC";
            ComPtr<IDWriteTextLayout> layout;
            dw->CreateTextLayout(t.c_str(), 1, fmt.Get(), 100, 60, &layout);
            Obj *o = new Obj(10, 10, 0);
            layout->SetInlineObject(o, {0, 1}); o->Release();
            ComPtr<ID2D1SolidColorBrush> br; rt->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0), &br);
            rt->BeginDraw(); rt->Clear(D2D1::ColorF(1, 1, 1)); rt->DrawTextLayout({0, 0}, layout.Get(), br.Get()); rt->EndDraw();
            WICRect rc = {0, 0, 100, 60};
            std::vector<BYTE> px(100 * 60 * 4);
            b->CopyPixels(&rc, 400, (UINT)px.size(), px.data());
            // weighted centroid row of glyph columns 0..55 and rect columns 60..95
            double gs = 0, gw = 0, rs = 0, rw = 0;
            for (int yy2 = 0; yy2 < 60; yy2++)
                for (int xx = 0; xx < 100; xx++) {
                    double ink = 255 - px[(yy2 * 100 + xx) * 4];
                    if (xx < 58) { gs += ink * yy2; gw += ink; } else { rs += ink * yy2; rw += ink; }
                }
            printf("snap y=%g mode %d: glyph centroid %.3f ink %.0f rect centroid %.3f ink %.0f\n", yy, mode, gw ? gs / gw : -1, gw, rw ? rs / rw : -1, rw);
        }
    }
    g_mode = 0;
    const wchar_t LRE = 0x202A, PDF = 0x202C, LRM = 0x200E;
    std::wstring heb3 = std::wstring(L"\u05D4\u05E0\u05D5\u05E1\u05D7\u05D4 ") + LRE + WJ + OBJ + L' ' + OBJ + L' ' + OBJ + WJ + PDF + L" \u05D1\u05D0\u05DE\u05E6\u05E2";
    lines("rtl lre", heb3, 400, 40, {}, true);
    std::wstring heb4 = std::wstring(L"\u05D4\u05E0\u05D5\u05E1\u05D7\u05D4 ") + LRM + OBJ + LRM + L' ' + LRM + OBJ + LRM + L' ' + LRM + OBJ + LRM + L" \u05D1\u05D0\u05DE\u05E6\u05E2";
    lines("rtl lrm", heb4, 400, 40, {}, true);
    std::wstring ltr = std::wstring(L"abc ") + LRI + WJ + OBJ + L' ' + OBJ + WJ + PDI + L" def";
    lines("ltr isolate", ltr, 400, 40);
    lines("hang +100 w50", std::wstring() + OBJ + L' ', 50, 40, {{1, 100.f}});
    lines("hang +100 w50 then x", std::wstring() + OBJ + L' ' + L'x', 50, 40, {{1, 100.f}});
    lines("lre breaks", std::wstring(L"aaa ") + LRE + WJ + OBJ + L' ' + OBJ + L' ' + OBJ + WJ + PDF + L" bbb", 60, 40);
    return 0;
}
