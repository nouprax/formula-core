#!/usr/bin/env python3
"""Generates crates/formula-core/src/symbol_table.rs.

The commands and their characters come from MathJax 4 (feature parity); the
atom class of each symbol comes from TeX itself where TeX defines it (LaTeX's
fontdef.dtx, amsfonts / amssymb, plain.tex), so spacing follows The TeXbook.
Symbols TeX does not define get the class of MathJax's operator dictionary.

Usage:
    scripts/gen-symbols.py MATHJAX_SRC TEX_DIR > crates/formula-core/src/symbol_table.rs

MATHJAX_SRC is a checkout of github.com/mathjax/MathJax-src; TEX_DIR holds
fontdef.dtx (github.com/latex3/latex2e base/), amssymb.dtx and amsfonts.dtx
(CTAN fonts/amsfonts/source/) and plain.tex (CTAN systems/knuth/dist/lib/).
"""

import os
import re
import subprocess
import sys

MATHJAX, TEX = sys.argv[1], sys.argv[2]
BASE = os.path.join(MATHJAX, "ts/input/tex/base/BaseMappings.ts")
AMS = os.path.join(MATHJAX, "ts/input/tex/ams/AmsMappings.ts")
OPDICT = os.path.join(MATHJAX, "ts/core/MmlTree/OperatorDictionary.ts")
# mathtools' delimiters (\lparen, \rparen).
MATHTOOLS = os.path.join(MATHJAX, "ts/input/tex/mathtools/MathtoolsMappings.ts")
# Extensions whose symbols are upright Ord atoms (MathJax's mi with
# mathvariant normal): upgreek, gensymb.
EXTENSIONS = [
    os.path.join(MATHJAX, "ts/input/tex/upgreek/UpgreekConfiguration.ts"),
    os.path.join(MATHJAX, "ts/input/tex/gensymb/GensymbConfiguration.ts"),
]

CLASSES = {
    "ORD": "Ord",
    "OP": "Op",
    "BIN": "Bin",
    "REL": "Rel",
    "OPEN": "Open",
    "CLOSE": "Close",
    "PUNCT": "Punct",
    "INNER": "Inner",
    "NONE": "Ord",
    "VCENTER": "Ord",
}
TEX_CLASSES = {
    "mathord": "Ord",
    "mathalpha": "Ord",
    "mathop": "Op",
    "mathbin": "Bin",
    "mathrel": "Rel",
    "mathopen": "Open",
    "mathclose": "Close",
    "mathpunct": "Punct",
}
PLAIN_CLASSES = ["Ord", "Op", "Bin", "Rel", "Open", "Close", "Punct", "Ord"]


def js_string(s):
    """The value of a single-quoted JavaScript string body."""
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "\\":
            n = s[i + 1]
            if n == "u" and s[i + 2] == "{":
                end = s.index("}", i)
                out.append(chr(int(s[i + 3 : end], 16)))
                i = end + 1
                continue
            if n == "u":
                out.append(chr(int(s[i + 2 : i + 6], 16)))
                i += 6
                continue
            out.append(n)
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


STR = r"'((?:[^'\\]|\\.)*)'"
ENTRY = re.compile(
    r"^\s*(?:(\w+)|" + STR + r"):\s*(?:" + STR + r"|\[\s*" + STR + r"\s*,\s*(\{[^}]*\})\s*\])",
    re.M,
)


def maps(path, kind):
    """{map name: [(key, char, attrs)]} for the maps of `kind` in `path`."""
    text = open(path, encoding="utf-8").read()
    out = {}
    for m in re.finditer(r"new (?:sm\.)?" + kind + r"\(\s*'([^']+)'[^{]*\{(.*?)\n\}\);", text, re.S):
        name, body = m.group(1), m.group(2)
        entries = []
        for e in ENTRY.finditer(body):
            key = e.group(1) or js_string(e.group(2))
            value = e.group(3) if e.group(3) is not None else e.group(4)
            entries.append((key, js_string(value), e.group(5) or ""))
        out[name] = entries
    return out


def tex_classes():
    """Command name -> class, from LaTeX, then AMS, then plain TeX."""
    classes = {}
    decl = re.compile(r"\\(?:ams@)?DeclareMath(?:Symbol|Delimiter)\{?\\(\w+)\}?\s*\{\\(math\w+)\}")
    # `\def\surd{{\mathchar"1270}}`: braces make it an Ord atom.
    macro = re.compile(r'(?:\\def|\\DeclareRobustCommand\*?)\s*\\(\w+)\s*\{(\{)?\\(?:mathchar|delimiter)"([0-7])')
    for f in ["fontdef.dtx", "amsfonts.dtx", "amssymb.dtx", "plain.tex"]:
        text = open(os.path.join(TEX, f), encoding="latin-1").read()
        for m in decl.finditer(text):
            if m.group(2) in TEX_CLASSES:
                classes.setdefault(m.group(1), TEX_CLASSES[m.group(2)])
        for m in macro.finditer(text):
            classes.setdefault(m.group(1), "Ord" if m.group(2) else PLAIN_CLASSES[int(m.group(3))])
        for m in re.finditer(r'\\mathchardef\\(\w+)="([0-7])', text):
            classes.setdefault(m.group(1), PLAIN_CLASSES[int(m.group(2))])
    return classes


def opdict():
    """Character -> class, from MathJax's operator dictionary (infix first)."""
    text = open(OPDICT, encoding="utf-8").read()
    kinds = {}
    for m in re.finditer(r"^\s*(\w+): OPDEF\([^)]*TEXCLASS\.(\w+)", text, re.M):
        kinds[m.group(1)] = CLASSES[m.group(2)]
    forms = {}
    for form in ["infix", "prefix", "postfix"]:
        block = re.search(form + r": \{(.*?)\n  \},", text, re.S).group(1)
        table = {}
        for m in re.finditer(STR + r":\s*(?:MO\.(\w+)|OPDEF\([^)]*TEXCLASS\.(\w+))", block):
            ch = js_string(m.group(1))
            cls = kinds.get(m.group(2)) if m.group(2) else CLASSES[m.group(3)]
            if cls and len(ch) == 1:
                table[ch] = cls
        forms[form] = table
    ranges = [
        (int(a, 16), int(b, 16), CLASSES[c])
        for a, b, c in re.findall(r"\[0x([0-9a-f]+), 0x([0-9a-f]+), TEXCLASS\.(\w+)", text)
    ]
    return forms, ranges


TEX_CLASS = tex_classes()
FORMS, RANGES = opdict()


def mathjax_class(ch):
    for form in ["infix", "prefix", "postfix"]:
        if ch in FORMS[form]:
            return FORMS[form][ch]
    for a, b, c in RANGES:
        if a <= ord(ch) <= b:
            return c
    return "Ord"


def explicit_class(attrs):
    m = re.search(r"texClass: TEXCLASS\.(\w+)", attrs)
    return CLASSES[m.group(1)] if m else None


ITALIC_GREEK_UPPER = {chr(0x391 + i): chr(0x1D6E2 + i) for i in range(25) if i != 17}
ITALIC_OTHER = {"\u0131": "\U0001d6a4", "\u0237": "\U0001d6a5"}
DOUBLE_STRUCK = {"k": "\U0001d55c"}

symbols = {}  # name -> (char, class, kind, source)
large = {}  # name -> (char, limits)
delimiters = {}  # name -> char


def add(name, ch, cls, kind, source):
    if name not in symbols:
        symbols[name] = (ch, cls, kind, source)


for path in [BASE, AMS]:
    for map_name, entries in maps(path, "CharacterMap").items():
        for key, ch, attrs in entries:
            # notChar is MathJax's internal character for \\not.
            if map_name == "not_remap" or key == "notChar" or len(ch) != 1:
                continue
            if map_name == "lcGreek":
                add(key, ch, "Ord", "GreekLower", "Greek")
            elif map_name == "ucGreek":
                add(key, ch, "Ord", "Variable", "Greek")
            elif map_name.endswith("mathchar0mi") or map_name == "mathchar7":
                variant = re.search(r"mathvariant: (?:VARIANT|TexConstant\.Variant)\.(\w+)", attrs)
                variant = variant.group(1) if variant else (None if map_name == "mathchar7" else "ITALIC")
                if variant == "ITALIC":
                    ch = ITALIC_GREEK_UPPER.get(ch, ITALIC_OTHER.get(ch, ch))
                elif variant == "DOUBLESTRUCK":
                    ch = DOUBLE_STRUCK.get(ch, ch)
                # Lowercase Greek variants (varkappa, digamma) are italic letters.
                kind = "GreekLower" if "\u03b1" <= ch <= "\u03ff" else "Fixed"
                add(key, ch, "Ord", kind, "mathchar0mi")
            elif map_name.endswith("mathchar0mo"):
                cls = TEX_CLASS.get(key) or explicit_class(attrs) or mathjax_class(ch)
                source = "TeX" if key in TEX_CLASS else ("MathJax" if explicit_class(attrs) else "opdict")
                if cls == "Op" and "largeop: false" not in attrs:
                    limits = "Display" if "movesupsub" in attrs else "Never"
                    large[key] = (ch, limits)
                    continue
                add(key, ch, cls, "Fixed", source)
    for map_name, entries in maps(path, "DelimiterMap").items():
        for key, ch, attrs in entries:
            if not key.startswith("\\") or len(ch) != 1:
                continue
            name = key[1:]
            delimiters[name] = ch
            cls = TEX_CLASS.get(name) or explicit_class(attrs) or mathjax_class(ch)
            source = "TeX" if name in TEX_CLASS else "MathJax"
            add(name, ch, cls, "Fixed", source)


for map_name, entries in maps(MATHTOOLS, "DelimiterMap").items():
    for key, ch, attrs in entries:
        name = key[1:]
        delimiters[name] = ch
        add(name, ch, TEX_CLASS.get(name) or mathjax_class(ch), "Fixed", "MathJax")


# upgreek and gensymb: upright, untouched by the math fonts, as upgreek's
# \DeclareMathSymbol{..}{\mathord}{upgreek}{..} symbols are.
for path in EXTENSIONS:
    for map_name, entries in maps(path, "CharacterMap").items():
        for key, ch, attrs in entries:
            add(key, ch, "Ord", "Fixed", map_name)


def named_ops():
    ops = {}
    for path, prefix in [(BASE, "BaseMethods"), (AMS, "AmsMethods")]:
        text = open(path, encoding="utf-8").read()
        for m in re.finditer(r"^\s*(\w+): \[?" + prefix + r"\.Named(Fn|Op)(?:, '([^']*)')?", text, re.M):
            shown = (m.group(3) or m.group(1)).replace("&thinsp;", "\u2009")
            ops[m.group(1)] = (shown, "Display" if m.group(2) == "Op" else "Never")
    return ops


def rust_char(ch):
    if ch == "\\":
        return "'\\\\'"
    if ch == "'":
        return "'\\''"
    if 0x20 < ord(ch) < 0x7F:
        return f"'{ch}'"
    return f"'\\u{{{ord(ch):04X}}}'"


commit = subprocess.run(
    ["git", "-C", MATHJAX, "rev-parse", "--short", "HEAD"], capture_output=True, text=True
).stdout.strip()
version = re.search(r'"version": "([^"]+)"', open(os.path.join(MATHJAX, "package.json")).read())
version = version.group(1) if version else "?"

print("//! Symbol tables generated by `scripts/gen-symbols.py`; do not edit.")
print("//!")
print(f"//! Commands and characters: MathJax {version} ({commit}), base and AMS,")
print("//! upgreek, gensymb and mathtools' delimiters.")
print("//! Atom classes: LaTeX `fontdef.dtx`, `amsfonts` / `amssymb` and plain TeX")
print("//! where they define the command, else MathJax's operator dictionary.")
print()
print("use crate::ast::AtomClass::{self, *};")
print("use crate::ast::Limits::{self, *};")
print()
print("/// How a symbol takes the current math font (`\\mathbf`, ...).")
print("#[derive(Debug, Clone, Copy, PartialEq, Eq)]")
print("pub(crate) enum Kind {")
print("    /// Unaffected, as TeX's fixed-family symbols.")
print("    Fixed,")
print("    /// A Latin letter: italic, or in the math font.")
print("    Letter,")
print("    /// A digit: upright, or in the math font.")
print("    Digit,")
print("    /// Upright, changed by the math font (TeX's class 7: uppercase Greek).")
print("    Variable,")
print("    /// Italic lowercase Greek: only `\\boldsymbol` and italic `\\sym...` change it.")
print("    GreekLower,")
print("}")
print()
print("/// `(command, character, class, kind)`, sorted by command.")
print("pub(crate) static SYMBOLS: &[(&str, char, AtomClass, Kind)] = &[")
for name in sorted(symbols):
    ch, cls, kind, source = symbols[name]
    print(f'    ("{name.replace(chr(92), chr(92) * 2)}", {rust_char(ch)}, {cls}, Kind::{kind}),')
print("];")
print()
print("/// Large operators: `(command, character, limits)`, sorted by command.")
print("pub(crate) static LARGE_OPERATORS: &[(&str, char, Limits)] = &[")
for name in sorted(large):
    ch, limits = large[name]
    print(f'    ("{name}", {rust_char(ch)}, {limits}),')
print("];")
print()
print("/// Delimiters for `\\left`, `\\right` and `\\big`: `(command, character)`.")
print("pub(crate) static DELIMITERS: &[(&str, char)] = &[")
for name in sorted(delimiters):
    print(f'    ("{name.replace(chr(92), chr(92) * 2)}", {rust_char(delimiters[name])}),')
print("];")
print()
print("/// `\\not` before a character with a negated form: `(character, negated)`,")
print("/// sorted by character.")
print("pub(crate) static NOT_REMAP: &[(char, char)] = &[")
negations = maps(BASE, "CharacterMap")["not_remap"]
for key, ch, _ in sorted(negations, key=lambda e: e[0]):
    print(f"    ({rust_char(key)}, {rust_char(ch)}),")
print("];")
print()
print("/// Operator names: `(command, text, limits)`, sorted by command.")
print("pub(crate) static OPERATOR_NAMES: &[(&str, &str, Limits)] = &[")
for name, (shown, limits) in sorted(named_ops().items()):
    print(f'    ("{name}", "{shown}", {limits}),')
print("];")
print()


report = os.environ.get("GEN_SYMBOLS_REPORT")
if report:
    with open(report, "w") as f:
        for name in sorted(symbols):
            ch, cls, kind, source = symbols[name]
            f.write(f"{name}\tU+{ord(ch):04X}\t{cls}\t{kind}\t{source}\n")
