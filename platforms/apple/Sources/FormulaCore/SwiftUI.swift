#if canImport(SwiftUI)
    import SwiftUI

    extension Renderer {
        /// An in-line formula as SwiftUI `Text`, `size` points to the em
        /// (the text's font size), to concatenate with other `Text`: one
        /// image per piece, on the text's baseline, joined by breakable
        /// spaces. Parts without a color of their own take the text's
        /// foreground style. SwiftUI's `Text` takes no glyph ids, so the
        /// glyphs are drawn as their outlines; and it cannot draw a `\*`'s
        /// `×` only where the line breaks, so it does not break there.
        public func text(_ latex: String, size: CGFloat, theme: [ThemeSlot: CGColor] = [:]) throws -> Text {
            var out = Text(verbatim: isolate.0 + "\u{2060}")
            let pieces = try self.pieces(latex)
            for (i, p) in pieces.enumerated() {
                // `Text` cannot size a space: the glue is part of the
                // piece's image, and a zero-width space is the break.
                let glue = p.penalty > -10000 ? p.glue : 0
                out = out + image(p.formula, size: size, glue: glue, theme: theme, label: i == 0 ? p.formula.alt : nil)
                if p.penalty <= -10000 {
                    out = out + Text(verbatim: "\u{2028}")
                } else if p.penalty < 10000, p.discretionary == nil {
                    out = out + Text(verbatim: "\u{200B}")
                } else {
                    out = out + Text(verbatim: "\u{2060}")
                }
            }
            return out + Text(verbatim: isolate.1)
        }

        private func image(
            _ f: Formula, size: CGFloat, glue: CGFloat, theme: [ThemeSlot: CGColor], label: String?
        ) -> Text {
            // The image takes in the ink that overhangs the advance (an
            // italic letter's), and a negative kern takes it back, so the
            // piece still advances by its width and glue. (Ink before the
            // origin, rare, is cut off.)
            let advance = f.width + glue
            let over = max(0, f.end - advance)
            let box = CGSize(width: (advance + over) * size, height: (f.ascent + f.descent) * size)
            let image = Image(size: box, label: label.map { Text(verbatim: $0) }) { ctx in
                ctx.translateBy(x: 0, y: f.ascent * size)
                f.paint(size, theme: theme) { path, explicitColor in
                    let shading: GraphicsContext.Shading =
                        explicitColor.map { .color(Color(cgColor: $0)) } ?? .foreground
                    ctx.fill(Path(path), with: shading)
                }
            }
            return Text(image).baselineOffset(-f.descent * size).kerning(-over * size)
        }
    }
#endif
