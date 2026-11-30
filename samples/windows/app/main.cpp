// The Win32 sample: samples/document.md as IDWriteTextLayouts with
// formula-core's inline objects, drawn with Direct2D, and one formula
// drawn on its own.
#include "../host/host.hpp"

#include <fstream>
#include <optional>
#include <sstream>

namespace {

using Microsoft::WRL::ComPtr;

struct App {
    ComPtr<IDWriteFactory> write;
    ComPtr<ID2D1Factory> d2d;
    ComPtr<ID2D1HwndRenderTarget> target;
    ComPtr<ID2D1SolidColorBrush> text, error;
    std::optional<fc::Renderer> math;
    std::optional<host::Page> page;
    std::string markdown;
    float width = 0;

    void paint(HWND window) {
        RECT r;
        GetClientRect(window, &r);
        if (!target) {
            d2d->CreateHwndRenderTarget(D2D1::RenderTargetProperties(),
                                        D2D1::HwndRenderTargetProperties(window, {UINT32(r.right), UINT32(r.bottom)}),
                                        &target);
            target->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0), &text);
            target->CreateSolidColorBrush(D2D1::ColorF(0.8f, 0, 0), &error);
            page.reset();
        }
        D2D1_SIZE_F area = target->GetSize();
        if (!page || width != area.width - 32) {
            width = area.width - 32;
            host::Style style;
            // tutorial:font
            // Optional: set the text in the formulas' face (Computer Modern),
            // as LaTeX does. Formulas look the same in any text font.
            style.collection = math->collection();
            style.family = L"NewComputerModern Math";
            // end
            style.size = 18;
            style.target = target.Get();
            style.text = text.Get();
            style.error = error.Get();
            page = host::render(write.Get(), markdown, style, width);
        }
        target->BeginDraw();
        target->Clear(D2D1::ColorF(1, 1, 1));
        page->draw(target.Get(), {16, 16}, text.Get());
        ID2D1RenderTarget *ctx = target.Get();
        ID2D1Brush *brush = text.Get();
        float y = 16 + page->height + 48;
        // tutorial:draw
        fc::Formula f = math->formula("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", true);
        f.draw(ctx, {16, y}, 32, brush); // the baseline origin, 32 DIPs to the em
        // end
        if (target->EndDraw() == HRESULT(D2DERR_RECREATE_TARGET)) {
            target.Reset();
        }
    }
};

LRESULT CALLBACK proc(HWND window, UINT message, WPARAM w, LPARAM l) {
    auto *app = reinterpret_cast<App *>(GetWindowLongPtrW(window, GWLP_USERDATA));
    switch (message) {
    case WM_PAINT: {
        PAINTSTRUCT ps;
        BeginPaint(window, &ps);
        app->paint(window);
        EndPaint(window, &ps);
        return 0;
    }
    case WM_SIZE:
        if (app && app->target) {
            app->target->Resize({LOWORD(l), HIWORD(l)});
            InvalidateRect(window, nullptr, FALSE);
        }
        return 0;
    case WM_DESTROY:
        PostQuitMessage(0);
        return 0;
    default:
        return DefWindowProcW(window, message, w, l);
    }
}

} // namespace

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE, PWSTR, int show) {
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    App app;
    DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
                        reinterpret_cast<IUnknown **>(app.write.GetAddressOf()));
    D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, app.d2d.GetAddressOf());
    // tutorial:init
    fc::Renderer math(app.write.Get()); // holds the options and the math font
    // end
    app.math.emplace(math);
    std::ifstream in(std::string(SAMPLE_DIR) + "/../document.md", std::ios::binary);
    std::stringstream s;
    s << in.rdbuf();
    app.markdown = s.str();

    WNDCLASSW c{};
    c.lpfnWndProc = proc;
    c.hInstance = instance;
    c.hCursor = LoadCursor(nullptr, IDC_ARROW);
    c.lpszClassName = L"formula-core sample";
    RegisterClassW(&c);
    HWND window = CreateWindowExW(0, c.lpszClassName, L"formula-core", WS_OVERLAPPEDWINDOW, CW_USEDEFAULT,
                                  CW_USEDEFAULT, 680, 900, nullptr, nullptr, instance, nullptr);
    SetWindowLongPtrW(window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(&app));
    ShowWindow(window, show);
    MSG m;
    while (GetMessageW(&m, nullptr, 0, 0) > 0) {
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    return 0;
}
