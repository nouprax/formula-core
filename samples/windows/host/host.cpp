#include "host.hpp"

#include <optional>

namespace host {

namespace {

std::string_view trim(std::string_view s) {
    while (!s.empty() && (s.front() == ' ' || s.front() == '\t' || s.front() == '\r')) {
        s.remove_prefix(1);
    }
    while (!s.empty() && (s.back() == ' ' || s.back() == '\t' || s.back() == '\r')) {
        s.remove_suffix(1);
    }
    return s;
}

void check(HRESULT hr, const char *what) {
    if (FAILED(hr)) {
        throw fc::Error(FC_STATUS_OK, what);
    }
}

/// Whether the text's first strong character is right to left (Hebrew,
/// Arabic): the paragraph's direction, as Unicode's P2 finds it.
bool rtl(const std::wstring &text) {
    for (wchar_t c : text) {
        if (c >= 0x0590 && c <= 0x08FF) {
            return true;
        }
        if ((c >= L'A' && c <= L'Z') || (c >= L'a' && c <= L'z')) {
            return false;
        }
    }
    return false;
}

/// A paragraph's text with its styles and formulas, before its layout.
struct Text {
    struct Range {
        UINT32 start, length;
        Inline::Kind kind;
    };
    struct Math {
        UINT32 at;
        fc::Fragment fragment;
    };
    std::wstring text;
    std::vector<Range> ranges;
    std::vector<Math> math;
    std::vector<std::pair<UINT32, UINT32>> errors;
};

} // namespace

std::vector<Block> parse(std::string_view markdown) {
    std::vector<Block> blocks;
    std::string paragraph;
    auto flush = [&]() {
        if (!paragraph.empty()) {
            blocks.push_back({Block::paragraph, paragraph});
        }
        paragraph.clear();
    };
    std::vector<std::string_view> lines;
    for (size_t start = 0; start <= markdown.size();) {
        size_t end = markdown.find('\n', start);
        if (end == std::string_view::npos) {
            end = markdown.size();
        }
        lines.push_back(markdown.substr(start, end - start));
        start = end + 1;
    }
    for (size_t i = 0; i < lines.size(); i++) {
        std::string_view line = trim(lines[i]);
        if (line == "$$") {
            flush();
            std::string body;
            for (i++; i < lines.size() && trim(lines[i]) != "$$"; i++) {
                if (!body.empty()) {
                    body += '\n';
                }
                body += std::string(trim(lines[i]));
            }
            blocks.push_back({Block::display, body});
        } else if (line.substr(0, 2) == "# ") {
            flush();
            blocks.push_back({Block::heading, std::string(line.substr(2))});
        } else if (line.empty()) {
            flush();
        } else {
            if (!paragraph.empty()) {
                paragraph += ' ';
            }
            paragraph += std::string(line);
        }
    }
    flush();
    return blocks;
}

std::vector<Inline> inlines(std::string_view text) {
    std::vector<Inline> out;
    std::string plain;
    auto flush = [&]() {
        if (!plain.empty()) {
            out.push_back({Inline::text, plain, {}});
        }
        plain.clear();
    };
    size_t i = 0;
    while (i < text.size()) {
        char c = text[i];
        size_t close;
        size_t mid;
        if (c == '$' && (close = text.find('$', i + 1)) != std::string_view::npos) {
            flush();
            out.push_back({Inline::math, std::string(text.substr(i + 1, close - i - 1)), {}});
            i = close + 1;
        } else if (c == '*' && (close = text.find('*', i + 1)) != std::string_view::npos) {
            flush();
            out.push_back({Inline::emphasis, "", inlines(text.substr(i + 1, close - i - 1))});
            i = close + 1;
        } else if (c == '[' && (mid = text.find("](", i)) != std::string_view::npos &&
                   (close = text.find(')', mid + 2)) != std::string_view::npos) {
            flush();
            out.push_back({Inline::link, std::string(text.substr(mid + 2, close - mid - 2)),
                           inlines(text.substr(i + 1, mid - i - 1))});
            i = close + 1;
        } else {
            plain += c;
            i++;
        }
    }
    flush();
    return out;
}

std::vector<std::pair<std::string, bool>> formulas(const std::vector<Block> &blocks) {
    std::vector<std::pair<std::string, bool>> out;
    auto walk = [&](const std::vector<Inline> &pieces, auto &self) -> void {
        for (const Inline &p : pieces) {
            if (p.kind == Inline::math) {
                out.push_back({p.value, false});
            } else {
                self(p.children, self);
            }
        }
    };
    for (const Block &b : blocks) {
        if (b.kind == Block::display) {
            out.push_back({b.text, true});
        } else {
            walk(inlines(b.text), walk);
        }
    }
    return out;
}

/// An in-line formula: wrapped at TeX's break points, or the host's
/// fallback (none).
static std::optional<fc::Fragment> formula(const fc::Renderer &math, const std::string &latex,
                                           const fc::Outcome &outcome, float size) {
    // tutorial:inline
    if (!outcome.error) {
        return math.fragment(latex, size);
    }
    // With noerrors the formula shows its source, red on yellow, as one box;
    // without a formula at all, the host shows the source as code.
    if (outcome.formula) {
        return math.fragment(latex, size, &*outcome.formula);
    }
    return std::nullopt;
    // end
}

void Page::draw(ID2D1RenderTarget *target, D2D1_POINT_2F origin, ID2D1Brush *brush) const {
    for (const Paragraph &p : paragraphs) {
        target->DrawTextLayout({origin.x, origin.y + p.top}, p.layout.Get(), brush);
    }
}

Page render(IDWriteFactory *factory, std::string_view markdown, const Style &style, float width) {
    float size = style.size;
    // tutorial:document
    fc::Options options;
    options.tags = fc::Numbers::ams;
    options.packages = {"noerrors"};
    fc::Renderer math(factory, options);
    std::vector<Block> blocks = parse(markdown);
    // Lay the page's formulas out together, so that numbers continue and
    // \eqref finds every \label; in-line formulas then know those labels.
    std::vector<fc::Outcome> outcomes = math.document(formulas(blocks), width / size);
    fc::Renderer running = math.extend(fc::Renderer::labels(outcomes));
    // end
    size_t next = 0;
    Page page;
    float top = 0;

    auto layout = [&](const Text &t, float em, bool wrap) {
        ComPtr<IDWriteTextFormat> format;
        check(factory->CreateTextFormat(style.family.c_str(), style.collection, DWRITE_FONT_WEIGHT_NORMAL,
                                        DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, em, L"en-us", &format),
              "CreateTextFormat");
        if (rtl(t.text)) {
            format->SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
        }
        if (!wrap) {
            format->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        }
        // tutorial:apply
        ComPtr<IDWriteTextLayout> out;
        check(factory->CreateTextLayout(t.text.data(), static_cast<UINT32>(t.text.size()), format.Get(), width, 1e6f,
                                        &out),
              "CreateTextLayout");
        for (const Text::Math &m : t.math) {
            m.fragment.apply(out.Get(), m.at, style.target, style.math ? style.math : style.text);
        }
        // end
        for (const Text::Range &r : t.ranges) {
            if (r.kind == Inline::emphasis) {
                out->SetFontStyle(DWRITE_FONT_STYLE_ITALIC, {r.start, r.length});
            } else {
                out->SetUnderline(TRUE, {r.start, r.length});
            }
        }
        for (const auto &[start, length] : t.errors) {
            out->SetDrawingEffect(style.error, {start, length});
        }
        DWRITE_TEXT_METRICS metrics;
        out->GetMetrics(&metrics);
        page.paragraphs.push_back({out, t.text, top});
        top += metrics.height + size * 0.75f;
    };

    auto walk = [&](const std::vector<Inline> &pieces, Text &t, float em, auto &self) -> void {
        for (const Inline &p : pieces) {
            UINT32 start = static_cast<UINT32>(t.text.size());
            if (p.kind == Inline::text) {
                t.text += fc::widen(p.value);
            } else if (p.kind == Inline::math) {
                const fc::Outcome &outcome = outcomes[next++];
                if (std::optional<fc::Fragment> f = formula(running, p.value, outcome, em)) {
                    t.text += f->text();
                    t.math.push_back({start, std::move(*f)});
                } else {
                    t.text += fc::widen("$" + p.value + "$");
                    t.errors.push_back({start, static_cast<UINT32>(t.text.size()) - start});
                }
            } else {
                self(p.children, t, em, self);
                t.ranges.push_back({start, static_cast<UINT32>(t.text.size()) - start, p.kind});
            }
        }
    };

    for (const Block &b : blocks) {
        if (b.kind == Block::display) {
            const fc::Outcome &outcome = outcomes[next++];
            Text t;
            // tutorial:display
            if (outcome.formula) {
                fc::Fragment f = math.display(b.text, size, width, &*outcome.formula);
                t.text = f.text();
                t.math.push_back({0, std::move(f)});
            } else {
                t.text = fc::widen(b.text);
                t.errors.push_back({0, static_cast<UINT32>(t.text.size())});
            }
            // end
            layout(t, size, false);
        } else {
            float em = b.kind == Block::heading ? size * 1.6f : size;
            Text t;
            walk(inlines(b.text), t, em, walk);
            layout(t, em, true);
        }
    }
    page.height = top > 0 ? top - size * 0.75f : 0;
    return page;
}

} // namespace host
