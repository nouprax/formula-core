#!/usr/bin/env python3
"""Lays out each formula of testdata/layout/formulas.tsv with XeLaTeX and
writes what TeX made of it to testdata/layout/tex.tsv.

XeTeX's math is tex.web's (The TeXbook's appendix G) with the OpenType
MATH table's constants in place of the fonts' parameters: the rules
formula-core follows. Each formula is set as `\\hbox{$...$}` (with
`\\displaystyle` for display ones) in New Computer Modern Math, the very
font file formula-core bundles, with unicode-math, amsmath, mathtools and
xcolor. TeX's `\\showbox` writes each box to the log; this script reads it
back and writes the box's width, height and depth, and every glyph (its
glyph id, character, baseline origin and size) and rule (its top-left
corner, width and height), in em, y down, from the left end of the
baseline.

Text (`\\text`, `\\mbox`) is in the text font, Latin Modern Roman, as in
LaTeX; formula-core sets it in the math font, whose letters are Computer
Modern's too. Its glyphs are written with the glyph id `-`: formula-core's
are compared with them by character. Operator names (`\\sin`) are in the
math font, as unicode-math sets them (each letter with its italic
correction, which formula-core leaves out).

Usage: python3 scripts/layout/tex.py
Needs xelatex (TeX Live 2023 or later, with unicode-math and lm) and
Python's fontTools (glyph advances and bounds, which `\\showbox` does not
show).
"""

import os
import re
import subprocess
import sys
import tempfile

from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTFont

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.normpath(os.path.join(here, "..", ".."))
data = os.path.join(root, "crates", "formula-core", "testdata", "layout")
font_dir = os.path.join(root, "fonts", "new-computer-modern-math")
math_font = os.path.join(font_dir, "NewCMMath-Regular.otf")

# The font size, in pt: 1 em.
SIZE = 10.0

# \mathrm, \mathbf, \mathit, \mathsf and \mathtt are the math font's
# alphabets (unicode-math's `sym` options), as in formula-core. The text
# font is Latin Modern Roman 10 at every size, as formula-core scales one
# font (fontspec would take Latin Modern's optical sizes, lmroman7 and
# lmroman5, in scripts).
PREAMBLE = r"""\documentclass{article}
\usepackage{amsmath,mathtools,xcolor}
\usepackage[mathrm=sym,mathbf=sym,mathit=sym,mathsf=sym,mathtt=sym]{unicode-math}
\setmainfont{lmroman10-regular.otf}
\setmathfont{NewCMMath-Regular.otf}[Path=%(font)s/]
\showboxdepth=100000 \showboxbreadth=100000
\begin{document}
"""

# \colon is amsmath's, `:` (U+003A, which unicode-math makes U+2236 in
# math) with \mathpunct's spacing. unicode-math defines its own when the
# document starts.
COLON = (
    r"\renewcommand{\colon}{\nobreak\mskip2mu\mathpunct{}\nonscript"
    r'\mkern-\thinmuskip{\Umathchar"0"0"003A}\mskip6mu plus1mu\relax}'
)

# TeX's \scriptspace is the font's SpaceAfterScript, as in formula-core
# (LaTeX sets 0.5pt; XeTeX does not take the font's).
PARAMETERS = r"\scriptspace=%(script_space)spt "


def formulas():
    with open(os.path.join(data, "formulas.tsv"), encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            ident, style, formula = line.split("\t", 2)
            yield ident, style, formula


class Font:
    def __init__(self, path):
        font = TTFont(path)
        self.font = font
        self.order = font.getGlyphOrder()
        self.upem = font["head"].unitsPerEm
        self.hmtx = font["hmtx"]
        self.cmap = font.getBestCmap()
        self.chars = {}
        for cp, name in sorted(self.cmap.items()):
            self.chars.setdefault(name, cp)
        self.index = {n: i for i, n in enumerate(self.order)}
        self.glyphs = font.getGlyphSet()

    def advance(self, gid):
        return self.hmtx[self.order[gid]][0] / self.upem

    def char(self, gid):
        return self.chars.get(self.order[gid], 0)

    def gid(self, ch):
        return self.index[self.cmap[ord(ch)]]

    def bounds(self, gid):
        """The glyph's height and depth, in em: what XeTeX gives a glyph."""
        pen = BoundsPen(self.glyphs)
        self.glyphs[self.order[gid]].draw(pen)
        if pen.bounds is None:
            return 0.0, 0.0
        return pen.bounds[3] / self.upem, -pen.bounds[1] / self.upem


NUM = r"-?[0-9.]+"
# A glue's or leaders' size: natural, stretch and shrink, with their orders.
SPEC = r"(?: (%s))?(?: plus (%s)(fil*)?)?(?: minus (%s)(fil*)?)?" % ((NUM,) * 3)
BOX = re.compile(r"\\([hv])box\((%s)\+(%s)\)x(%s)(?:, glue set (- )?(%s)(fil*)?)?(?:, shifted (%s))?" % ((NUM,) * 5))
GLYPH = re.compile(r"\\(\S+)/(%s) glyph#(\d+)$" % NUM)
WORD = re.compile(r"\\(\S+)/(%s) (.*)$" % NUM)
RULE = re.compile(r"\\rule\((%s|\*)\+(%s|\*)\)x(%s|\*)" % (NUM, NUM, NUM))
KERN = re.compile(r"\\kern ?(%s)" % NUM)
GLUE = re.compile(r"\\glue(?:\(\\\w+\))?" + SPEC + "$")
LEADERS = re.compile(r"\\([cx]?)leaders" + SPEC + "$")
MATH = re.compile(r"\\math(?:on|off)(?:, surrounded (%s))?" % NUM)
IGNORED = ("\\penalty", "\\special", "\\write", "\\mark", "\\discretionary", "\\XeTeXinterchar")


class Node:
    def __init__(self, depth, text):
        self.depth, self.text, self.children = depth, text, []


def tree(lines):
    """The box `\\showbox` wrote, as nodes: a line's dots are its depth."""
    top = Node(0, lines[0])
    stack = [top]
    for line in lines[1:]:
        depth = len(line) - len(line.lstrip("."))
        node = Node(depth, line[depth:])
        while stack[-1].depth >= depth:
            stack.pop()
        stack[-1].children.append(node)
        stack.append(node)
    return top


class Walk:
    """Writes the glyphs and rules of a box, positions in pt, y down."""

    def __init__(self, fonts):
        self.fonts = fonts
        self.out = []

    def font(self, name):
        for key, font in self.fonts.items():
            if key in name:
                return key, font
        sys.exit("unknown font " + name)

    def glyph(self, name, size, gid, x, y):
        key, font = self.font(name)
        # Text fonts' glyphs are compared by character.
        shown = gid if key == "NewCMMath" else "-"
        self.out.append(("G", shown, font.char(gid), x, y, size))
        return font

    def box(self, node, x, y):
        m = BOX.match(node.text)
        kind = m.group(1)
        height, depth, width = float(m.group(2)), float(m.group(3)), float(m.group(4))
        sign = -1 if m.group(5) else 1
        ratio = float(m.group(6) or 0)
        order = m.group(7) or ""

        def glue(m):
            # The glue as the box sets it (tex.web §625); leaders' kind is
            # their first group.
            g = m.groups()[-5:]
            size = float(g[0] or 0)
            if sign > 0 and g[1] and (g[2] or "") == order:
                size += ratio * float(g[1])
            if sign < 0 and g[3] and (g[4] or "") == order:
                size -= ratio * float(g[3])
            return size

        if kind == "h":
            self.hlist(node, x, y, height, depth, glue)
        else:
            self.vlist(node, x, y - height, width, glue)

    def hlist(self, node, x, y, height, depth, glue):
        cx = x
        for n in node.children:
            t = n.text
            if m := BOX.match(t):
                self.box(n, cx, y + float(m.group(8) or 0))
                cx += float(m.group(4))
            elif m := GLYPH.match(t):
                size, gid = float(m.group(2)), int(m.group(3))
                font = self.glyph(m.group(1), size, gid, cx, y)
                cx += font.advance(gid) * size
            elif m := RULE.match(t):
                # A rule's running height and depth are the box's.
                h = height if m.group(1) == "*" else float(m.group(1))
                d = depth if m.group(2) == "*" else float(m.group(2))
                w = float(m.group(3))
                self.out.append(("R", cx, y - h, w, h + d))
                cx += w
            elif m := KERN.match(t):
                cx += float(m.group(1))
            elif m := GLUE.match(t):
                cx += glue(m)
            elif m := LEADERS.match(t):
                size = glue(m)
                self.leaders(m.group(1), n.children[0], x, cx, y, size, height, depth)
                cx += size
            elif m := MATH.match(t):
                cx += float(m.group(1) or 0)
            elif t.startswith(IGNORED):
                pass
            elif m := WORD.match(t):
                # A word of text: XeTeX shapes it; its glyphs are its
                # characters, at their advances.
                key, font = self.font(m.group(1))
                size = float(m.group(2))
                for ch in m.group(3):
                    gid = font.gid(ch)
                    self.glyph(m.group(1), size, gid, cx, y)
                    cx += font.advance(gid) * size
            else:
                sys.exit("unknown node in an hbox: " + t)

    def leaders(self, kind, leader, origin, x, y, size, height, depth):
        """The box (or rule) repeated over the glue (tex.web §626-628):
        \\leaders aligned with the enclosing box, \\cleaders centered,
        \\xleaders spread out."""
        if m := RULE.match(leader.text):
            h = height if m.group(1) == "*" else float(m.group(1))
            d = depth if m.group(2) == "*" else float(m.group(2))
            self.out.append(("R", x, y - h, size, h + d))
            return
        m = BOX.match(leader.text)
        lw = float(m.group(4))
        shift = float(m.group(8) or 0)
        if kind == "":
            start = origin + -(-(x - origin) // lw) * lw
            count, step = int((x + size - start) // lw), lw
        else:
            count = int(size // lw)
            left = size - count * lw
            if kind == "c":
                start, step = x + left / 2, lw
            else:
                gap = left / (count + 1)
                start, step = x + gap, lw + gap
        for k in range(count):
            self.box(leader, start + k * step, y + shift)

    def vlist(self, node, x, top, width, glue):
        cy = top
        for n in node.children:
            t = n.text
            if m := BOX.match(t):
                cy += float(m.group(2))
                self.box(n, x + float(m.group(8) or 0), cy)
                cy += float(m.group(3))
            elif m := GLYPH.match(t):
                # A delimiter or radical sign XeTeX put in the vbox itself.
                size, gid = float(m.group(2)), int(m.group(3))
                _, font = self.font(m.group(1))
                h, d = font.bounds(gid)
                cy += h * size
                self.glyph(m.group(1), size, gid, x, cy)
                cy += d * size
            elif m := RULE.match(t):
                # A rule's running width is the box's.
                h, d = float(m.group(1)), float(m.group(2))
                w = width if m.group(3) == "*" else float(m.group(3))
                self.out.append(("R", x, cy, w, h + d))
                cy += h + d
            elif m := KERN.match(t):
                cy += float(m.group(1))
            elif m := GLUE.match(t):
                cy += glue(m)
            elif t.startswith(IGNORED):
                pass
            else:
                sys.exit("unknown node in a vbox: " + t)


def main():
    fonts = {
        "NewCMMath": Font(math_font),
        "lmroman10": Font(
            subprocess.run(["kpsewhich", "lmroman10-regular.otf"], capture_output=True, text=True).stdout.strip()
        ),
    }
    constants = fonts["NewCMMath"].font["MATH"].table.MathConstants
    parameters = PARAMETERS % {"script_space": constants.SpaceAfterScript.Value / fonts["NewCMMath"].upem * SIZE}
    idents, body = [], []
    for ident, style, formula in formulas():
        prefix = r"\displaystyle " if style == "display" else ""
        idents.append(ident)
        body.append(r"\setbox0\hbox{%s$%s%s$}\showbox0" % (parameters, prefix, formula))
    with tempfile.TemporaryDirectory() as work:
        with open(os.path.join(work, "layout.tex"), "w", encoding="utf-8") as f:
            f.write(PREAMBLE % {"font": font_dir})
            f.write(COLON + "\n" + "\n".join(body) + "\n\\end{document}\n")
        # One log line per line TeX writes, however long.
        env = dict(os.environ, max_print_line="1000000")
        subprocess.run(
            ["xelatex", "-interaction=nonstopmode", "-no-pdf", "layout.tex"],
            cwd=work,
            capture_output=True,
            env=env,
        )
        with open(os.path.join(work, "layout.log"), encoding="utf-8", errors="replace") as f:
            log = f.read().split("\n")
    # Each \showbox writes `> \box0=`, the box, a blank line and `! OK.`;
    # any other error is a formula TeX does not take.
    boxes = []
    i = 0
    while i < len(log):
        if log[i].startswith("! ") and log[i] != "! OK.":
            sys.exit("xelatex: " + "\n".join(log[i : i + 8]))
        if log[i] == "> \\box0=":
            j = i + 1
            while log[j]:
                j += 1
            boxes.append(log[i + 1 : j])
            i = j
        i += 1
    if len(boxes) != len(idents):
        sys.exit("xelatex wrote %d boxes for %d formulas" % (len(boxes), len(idents)))
    rows = []
    for ident, lines in zip(idents, boxes):
        top = tree(lines)
        m = BOX.match(top.text)
        w, h, d = (float(m.group(k)) / SIZE for k in (4, 2, 3))
        rows.append("%s\tB\t%.5f\t%.5f\t%.5f" % (ident, w, h, d))
        walk = Walk(fonts)
        walk.box(top, 0.0, 0.0)
        for o in walk.out:
            if o[0] == "G":
                _, gid, ch, x, y, size = o
                rows.append("%s\tG\t%s\t%04X\t%.5f\t%.5f\t%.4f" % (ident, gid, ch, x / SIZE, y / SIZE, size / SIZE))
            else:
                _, x, y, w, h = o
                rows.append("%s\tR\t%.5f\t%.5f\t%.5f\t%.5f" % (ident, x / SIZE, y / SIZE, w / SIZE, h / SIZE))
    with open(os.path.join(data, "tex.tsv"), "w", encoding="utf-8") as f:
        f.write(
            "# Written by scripts/layout/tex.py: XeTeX's layout of formulas.tsv.\n"
            "# id, B, width, height, depth | id, G, glyph id (- in the text font),\n"
            "# character, x, y, size | id, R, x, y, width, height. In em, y down,\n"
            "# from the left end of the baseline.\n"
        )
        f.write("\n".join(rows) + "\n")


main()
