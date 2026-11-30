// A tiny stand-in for "your Markdown renderer": it knows paragraphs,
// `# headings`, `*emphasis*`, `[links](url)`, `$…$` and `$$…$$`, and builds
// one IDWriteTextLayout per block with formula-core's inline objects, as a
// real host would at its math nodes. It is sample code, not part of the
// library.
#ifndef HOST_HPP
#define HOST_HPP

#include <formula_core.hpp>

#include <string>
#include <string_view>
#include <vector>

namespace host {

using Microsoft::WRL::ComPtr;

/// A block of the document.
struct Block {
    enum Kind { heading, paragraph, display } kind;
    std::string text;
};

/// A piece of a line of text.
struct Inline {
    enum Kind { text, math, emphasis, link } kind;
    std::string value; // the text, the LaTeX or the link's target
    std::vector<Inline> children;
};

/// Splits a document into blocks: headings, paragraphs and displays.
std::vector<Block> parse(std::string_view markdown);

/// The pieces of a line of text: text, math, emphasis and links.
std::vector<Inline> inlines(std::string_view text);

/// Every formula of the blocks, in order, as fc::Renderer::document takes them.
std::vector<std::pair<std::string, bool>> formulas(const std::vector<Block> &blocks);

/// How the host sets its text.
struct Style {
    /// The text's font: a family in a collection (null: the system's).
    IDWriteFontCollection *collection = nullptr;
    std::wstring family;
    float size = 18; // DIPs
    /// Where the page is drawn, and its brushes: the text's, the formulas'
    /// (the snapshot tests hide the text and keep the formulas), and the
    /// fallback for a formula that has none.
    ID2D1RenderTarget *target = nullptr;
    ID2D1Brush *text = nullptr;
    ID2D1Brush *math = nullptr;
    ID2D1Brush *error = nullptr;
};

/// One block, laid out.
struct Paragraph {
    ComPtr<IDWriteTextLayout> layout;
    std::wstring text;
    float top; // DIPs from the top of the page
};

/// The document, laid out `width` DIPs wide.
struct Page {
    std::vector<Paragraph> paragraphs;
    float height = 0;

    /// Draws it with its top left at `origin`, text in `brush`.
    void draw(ID2D1RenderTarget *target, D2D1_POINT_2F origin, ID2D1Brush *brush) const;
};

/// Lays the document out `width` DIPs wide.
Page render(IDWriteFactory *factory, std::string_view markdown, const Style &style, float width);

} // namespace host

#endif
