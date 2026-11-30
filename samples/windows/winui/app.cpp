// The WinUI 3 XAML sample (C++/WinRT): samples/document.md as a
// RichTextBlock. XAML's text engine takes no DirectWrite inline objects, so
// each formula (each piece of an in-line one) is an Image in an
// InlineUIContainer, drawn by formula-core with Direct2D at the window's
// scale, and joined to the next by a space as wide as TeX's glue.
#include <windows.h>
#include <unknwn.h>
#include <wincodec.h>
// windows.h defines it; Storyboard has a method of that name.
#undef GetCurrentTime

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Storage.Streams.h>
#include <winrt/Windows.UI.Text.h>
#include <winrt/Windows.UI.Xaml.Interop.h>
#include <winrt/Microsoft.UI.h>
#include <winrt/Microsoft.UI.Text.h>
#include <winrt/Microsoft.UI.Xaml.h>
#include <winrt/Microsoft.UI.Xaml.Automation.h>
#include <winrt/Microsoft.UI.Xaml.Controls.h>
#include <winrt/Microsoft.UI.Xaml.Documents.h>
#include <winrt/Microsoft.UI.Xaml.Markup.h>
#include <winrt/Microsoft.UI.Xaml.Media.h>
#include <winrt/Microsoft.UI.Xaml.Media.Imaging.h>
#include <winrt/Microsoft.UI.Xaml.XamlTypeInfo.h>

#include "../host/host.hpp"

#include <filesystem>
#include <fstream>
#include <optional>
#include <sstream>

namespace {

namespace ux = winrt::Microsoft::UI::Xaml;
namespace docs = winrt::Microsoft::UI::Xaml::Documents;
using Microsoft::WRL::ComPtr;

constexpr float points = 18; // the text's size, DIPs
constexpr const wchar_t *family = L"Segoe UI";

/// Direct2D on WIC bitmaps, and the advance of a space in the text's font.
struct Graphics {
    ComPtr<IDWriteFactory> write;
    ComPtr<ID2D1Factory> d2d;
    ComPtr<IWICImagingFactory> wic;
    float space = 0.25f; // em

    Graphics() {
        DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
                            reinterpret_cast<IUnknown **>(write.GetAddressOf()));
        D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, d2d.GetAddressOf());
        CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&wic));
        // The space's advance in the RichTextBlock's font, for the glue.
        ComPtr<IDWriteFontCollection> fonts;
        write->GetSystemFontCollection(&fonts);
        UINT32 index = 0;
        BOOL exists = FALSE;
        if (SUCCEEDED(fonts->FindFamilyName(family, &index, &exists)) && exists) {
            ComPtr<IDWriteFontFamily> f;
            ComPtr<IDWriteFont> font;
            ComPtr<IDWriteFontFace> face;
            fonts->GetFontFamily(index, &f);
            f->GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                                    &font);
            font->CreateFontFace(&face);
            UINT32 c = L' ';
            UINT16 id = 0;
            DWRITE_GLYPH_METRICS m{};
            DWRITE_FONT_METRICS fm{};
            face->GetGlyphIndices(&c, 1, &id);
            face->GetDesignGlyphMetrics(&id, 1, &m);
            face->GetMetrics(&fm);
            space = float(m.advanceWidth) / fm.designUnitsPerEm;
        }
    }
};

/// One formula as an Image for an InlineUIContainer, `em` DIPs to the em,
/// drawn at `scale` pixels to the DIP. Its layout box is the formula's:
/// the advance wide, with its bottom `descent` below the baseline (an
/// InlineUIContainer puts its child's bottom on the baseline); the ink
/// overhangs it through negative margins.
ux::Controls::Image picture(Graphics &g, const fc::Formula &f, float em, double scale, D2D1_COLOR_F color) {
    float left = std::min(0.0f, f.start()) * em;
    float right = std::max(f.width(), f.end()) * em;
    float height = (f.ascent() + f.descent()) * em;
    UINT w = std::max(1u, UINT(std::ceil((right - left) * scale)));
    UINT h = std::max(1u, UINT(std::ceil(height * scale)));
    ux::Media::Imaging::WriteableBitmap bitmap{int(w), int(h)};
    ComPtr<IWICBitmap> pixels;
    g.wic->CreateBitmap(w, h, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad, &pixels);
    D2D1_RENDER_TARGET_PROPERTIES props = D2D1::RenderTargetProperties(
        D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED),
        float(96 * scale), float(96 * scale));
    ComPtr<ID2D1RenderTarget> target;
    g.d2d->CreateWicBitmapRenderTarget(pixels.Get(), props, &target);
    ComPtr<ID2D1SolidColorBrush> brush;
    target->CreateSolidColorBrush(color, &brush);
    target->BeginDraw();
    f.draw(target.Get(), {-left, f.ascent() * em}, em, brush.Get());
    target->EndDraw();
    WICRect all{0, 0, int(w), int(h)};
    winrt::Windows::Storage::Streams::IBuffer buffer = bitmap.PixelBuffer();
    pixels->CopyPixels(&all, w * 4, buffer.Length(), buffer.data());
    bitmap.Invalidate();

    ux::Controls::Image image;
    image.Source(bitmap);
    image.Stretch(ux::Media::Stretch::Fill);
    image.Width(right - left);
    image.Height(height);
    image.Margin({left, 0, -(right - f.width() * em), -f.descent() * em});
    ux::Automation::AutomationProperties::SetName(image, winrt::hstring(fc::widen(f.alt())));
    return image;
}

docs::Run run(const std::wstring &text) {
    docs::Run r;
    r.Text(text);
    return r;
}

/// The page, built from the shared host's blocks and the formulas'
/// outcomes.
struct Page {
    Graphics g;
    /// Pixels to the DIP, at which the formulas are drawn.
    double scale = GetDpiForSystem() / 96.0;
    D2D1_COLOR_F ink = D2D1::ColorF(0, 0, 0);

    /// A space `glue` em wide in text `em` DIPs to the em: its character
    /// spacing (in 1/1000 em) makes up the difference to the font's own.
    docs::Run glue(const wchar_t *text, float value) {
        docs::Run r = run(text);
        r.CharacterSpacing(int(std::lround((value - g.space) * 1000)));
        return r;
    }

    // tutorial:xaml
    /// An in-line formula: one image per piece, joined by spaces the
    /// RichTextBlock may break at (U+0020) or not (U+00A0, U+2060), and a
    /// LineBreak at `\\`; inside a left-to-right embedding.
    void formula(winrt::Windows::Foundation::Collections::IVector<docs::Inline> out,
                 const std::vector<fc::Piece> &pieces, float em) {
        out.Append(run({wchar_t(0x202A), wchar_t(0x2060)})); // LEFT-TO-RIGHT EMBEDDING, WORD JOINER
        for (const fc::Piece &p : pieces) {
            docs::InlineUIContainer box;
            box.Child(picture(g, p.formula, em, scale, ink));
            out.Append(box);
            if (p.penalty <= -10000) {
                out.Append(docs::LineBreak());
            } else if (p.penalty < 10000) {
                out.Append(glue(L" ", p.glue));
            } else if (p.glue != 0) {
                out.Append(glue(L"\u00A0", p.glue));
            } else {
                out.Append(run(L"\u2060"));
            }
        }
        out.Append(run({wchar_t(0x202C)})); // POP DIRECTIONAL FORMATTING
    }
    // end

    ux::Controls::RichTextBlock build(const std::string &markdown, float width) {
        fc::Options options;
        options.tags = fc::Numbers::ams;
        options.packages = {"noerrors"};
        fc::Renderer math(g.write.Get(), options);
        std::vector<host::Block> blocks = host::parse(markdown);
        std::vector<fc::Outcome> outcomes = math.document(host::formulas(blocks), width / points);
        fc::Renderer running = math.extend(fc::Renderer::labels(outcomes));
        size_t next = 0;

        ux::Controls::RichTextBlock text;
        text.FontFamily(ux::Media::FontFamily(family));
        text.FontSize(points);
        text.Width(width);
        text.TextWrapping(ux::TextWrapping::Wrap);

        auto walk = [&](const std::vector<host::Inline> &pieces,
                        winrt::Windows::Foundation::Collections::IVector<docs::Inline> out, float em,
                        auto &self) -> void {
            for (const host::Inline &p : pieces) {
                if (p.kind == host::Inline::text) {
                    out.Append(run(fc::widen(p.value)));
                } else if (p.kind == host::Inline::math) {
                    const fc::Outcome &o = outcomes[next++];
                    if (!o.error) {
                        formula(out, running.pieces(p.value), em);
                    } else if (o.formula) {
                        formula(out, {fc::Piece{*o.formula, 10000, 0, std::nullopt}}, em);
                    } else {
                        docs::Run r = run(fc::widen("$" + p.value + "$"));
                        r.Foreground(ux::Media::SolidColorBrush(winrt::Microsoft::UI::Colors::Red()));
                        out.Append(r);
                    }
                } else if (p.kind == host::Inline::emphasis) {
                    docs::Italic span;
                    self(p.children, span.Inlines(), em, self);
                    out.Append(span);
                } else {
                    // A Hyperlink holds only text, so a link is underlined.
                    docs::Underline span;
                    self(p.children, span.Inlines(), em, self);
                    out.Append(span);
                }
            }
        };

        for (const host::Block &b : blocks) {
            docs::Paragraph paragraph;
            paragraph.Margin({0, 0, 0, points * 0.75});
            if (b.kind == host::Block::display) {
                const fc::Outcome &o = outcomes[next++];
                if (o.formula) {
                    paragraph.TextAlignment(o.formula->tags().empty() ? ux::TextAlignment::Center
                                                                      : ux::TextAlignment::Left);
                    docs::InlineUIContainer box;
                    box.Child(picture(g, *o.formula, points, scale, ink));
                    paragraph.Inlines().Append(box);
                } else {
                    paragraph.Inlines().Append(run(fc::widen(b.text)));
                }
            } else {
                float em = b.kind == host::Block::heading ? points * 1.6f : points;
                paragraph.FontSize(em);
                walk(host::inlines(b.text), paragraph.Inlines(), em, walk);
            }
            text.Blocks().Append(paragraph);
        }
        return text;
    }
};

/// samples/document.md, found from the executable's folder upwards.
std::string document() {
    wchar_t path[MAX_PATH];
    GetModuleFileNameW(nullptr, path, MAX_PATH);
    for (std::filesystem::path p = std::filesystem::path(path).parent_path();
         p.has_parent_path() && p != p.parent_path(); p = p.parent_path()) {
        std::filesystem::path file = p / "samples" / "document.md";
        if (std::filesystem::exists(file)) {
            std::ifstream in(file, std::ios::binary);
            std::stringstream s;
            s << in.rdbuf();
            return s.str();
        }
    }
    return "samples/document.md not found.";
}

struct App : ux::ApplicationT<App, ux::Markup::IXamlMetadataProvider> {
    void OnLaunched(ux::LaunchActivatedEventArgs const &) {
        UnhandledException([](auto &&, ux::UnhandledExceptionEventArgs const &e) { report(e.Message()); });
        try {
            Resources().MergedDictionaries().Append(ux::Controls::XamlControlsResources());
            window = ux::Window();
            window.Title(L"formula-core (WinUI)");
            ux::Controls::ScrollViewer scroll;
            ux::Controls::StackPanel panel;
            panel.Padding({16, 16, 16, 16});
            page.ink = RequestedTheme() == ux::ApplicationTheme::Dark ? D2D1::ColorF(1, 1, 1) : D2D1::ColorF(0, 0, 0);
            panel.Children().Append(page.build(document(), 600));
            scroll.Content(panel);
            window.Content(scroll);
            window.Activate();
        } catch (const winrt::hresult_error &e) {
            report(e.message());
            throw;
        } catch (const std::exception &e) {
            report(winrt::to_hstring(e.what()));
            throw;
        }
    }

    /// Writes an error next to the executable (winui.log), for CI.
    static void report(const winrt::hstring &message) {
        wchar_t path[MAX_PATH];
        GetModuleFileNameW(nullptr, path, MAX_PATH);
        std::ofstream(std::filesystem::path(path).replace_filename("winui.log"), std::ios::app)
            << winrt::to_string(message) << "\n";
    }

    ux::Markup::IXamlType GetXamlType(winrt::Windows::UI::Xaml::Interop::TypeName const &type) {
        return provider.GetXamlType(type);
    }
    ux::Markup::IXamlType GetXamlType(winrt::hstring const &name) { return provider.GetXamlType(name); }
    winrt::com_array<ux::Markup::XmlnsDefinition> GetXmlnsDefinitions() { return provider.GetXmlnsDefinitions(); }

    ux::XamlTypeInfo::XamlControlsXamlMetaDataProvider provider;
    ux::Window window{nullptr};
    Page page;
};

} // namespace

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    winrt::init_apartment(winrt::apartment_type::single_threaded);
    ux::Application::Start([](auto &&) { winrt::make<App>(); });
    return 0;
}
