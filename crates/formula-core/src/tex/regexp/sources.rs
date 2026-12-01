//! The regular expressions of MathJax's TeX input and of mhchemParser,
//! compiled to Rust when the program is built: `data.rs` holds a matcher
//! of each, made from [`MATHJAX`], `mhchem::parser::REGEXP_PATTERNS` and
//! [`MHCHEM`] by `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core
//! regexp::sources` (a test checks it is current). A pattern is found by
//! its source and flags when the program is compiled ([`compiled_with`],
//! in a constant, as [`super::re`] does), so nothing is compiled or looked
//! up while it runs.
//!
//! `testdata/regexp/mathjax.tsv` lists the regular expression literals of
//! MathJax's TeX input (`scripts/regexp/dump.mjs`); a test checks that
//! each is in [`MATHJAX`] or in [`NOT_COMPILED`], with the reason.

use super::RegExp;

/// The regular expressions of MathJax's TeX input the code uses: where
/// each is in MathJax 4.1.3 (`ts/input/tex/`), its source and its flags.
#[cfg(test)]
pub(crate) const MATHJAX: &[(&str, &str, &str)] = &[
    (r"ParseUtil.ts:133", r"^\s+", r""),
    (
        r"ParseUtil.ts:134",
        r"([^\\\s]|^)((?:\\\\)*(?:\\\s)?)?\s+$",
        r"",
    ),
    (r"ParseUtil.ts:433", r" +", r"g"),
    (
        r"ParseUtil.ts:451",
        r"\\?[${}\\]|\\\(|\\(?:eq)?ref\s*\{|\\U",
        r"",
    ),
    (r"ParseUtil.ts:503", r"^(eq)?ref\s*\{", r""),
    (r"ParseUtil.ts:540", r"[${}\\]", r""),
    (
        r"ParseUtil.ts:547",
        r"^\s*(?:([0-9A-F])|\{\s*([0-9A-F]+)\s*\})",
        r"",
    ),
    (r"ParseUtil.ts:604", r"\n+", r"g"),
    (r"ParseUtil.ts:735", r"[1-9]", r""),
    (r"ParseUtil.ts:766", r"^[a-z]", r"i"),
    (r"ParseUtil.ts:766", r"(^|[^\\])(\\\\)*\\[a-z]+$", r"i"),
    (
        r"TexError.ts:26",
        r"%(\d+|\{\d+\}|\{[a-z]+:%\d+(?:\|(?:%\{\d+\}|%.|[^}])*)+\}|.)",
        r"g",
    ),
    (r"TexError.ts:71", r"^\{([a-z]+):%(\d+)\|(.*)\}$", r""),
    (r"TexParser.ts:292", r"\s", r""),
    (
        r"TexParser.ts:311",
        r"^(([a-z]+) ?|[\uD800-\uDBFF].|.)",
        r"i",
    ),
    (r"UnitUtil.ts:130", r",", r""),
    (r"UnitUtil.ts:171", r"\\$", r""),
    (r"UnitUtil.ts:171", r" $", r""),
    (r"ams/AmsMappings.ts:42", r"[-*]", r"i"),
    (r"ams/AmsMethods.ts:148", r"[^0-9]", r""),
    (r"ams/AmsMethods.ts:242", r"[^0-9]", r""),
    (r"amscd/AmsCdMethods.ts:69", r"[><VA.|=]", r""),
    (
        r"base/BaseConfiguration.ts:225",
        r"^(?:[0-9]+(?:\{,\}[0-9]{3})*(?:\.[0-9]*)?|\.[0-9]+)",
        r"",
    ),
    (r"base/BaseConfiguration.ts:226", r"[0-9.,]", r""),
    (r"base/BaseConfiguration.ts:228", r"[a-zA-Z]", r""),
    (r"base/BaseMappings.ts:49", r"^\\", r""),
    (r"base/BaseMethods.ts:68", r"\s+", r"g"),
    (r"base/BaseMethods.ts:191", r"\d", r""),
    (r"base/BaseMethods.ts:268", r"\d", r""),
    (r"base/BaseMethods.ts:604", r"&thinsp;", r""),
    (r"base/BaseMethods.ts:686", r"withdelims$", r""),
    (r"base/BaseMethods.ts:691", r"^\\above", r""),
    (r"base/BaseMethods.ts:694", r"^\\atop", r""),
    (r"base/BaseMethods.ts:778", r"-?[0-9]+", r""),
    (r"base/BaseMethods.ts:1076", r"^\s+", r""),
    (
        r"base/BaseMethods.ts:1092",
        r#"^([a-z]+)\s*=\s*('[^'\n]*'|"[^"\n]*"|[^ ,\n]*)[\s\n]*,?[\s\n]*"#,
        r"i",
    ),
    (r"base/BaseMethods.ts:1099", r"[\s\n=]", r""),
    (r"base/BaseMethods.ts:1114", r#"^(['"])(.*)\1$"#, r""),
    (r"base/BaseMethods.ts:1687", r"^((\\cr)[^a-zA-Z]|\\\\)", r""),
    (r"base/BaseMethods.ts:1708", r"^\s*\\text[^a-zA-Z]", r""),
    (r"base/BaseMethods.ts:1709", r"\s+$", r""),
    (r"base/BaseMethods.ts:1863", r"^\d+$", r""),
    (r"base/BaseMethods.ts:1889", r"\\", r""),
    (r"base/BaseMethods.ts:2038", r"^([lcr]{1,3})?$", r""),
    (r"bbox/BboxConfiguration.ts:42", r",", r""),
    (
        r"bbox/BboxConfiguration.ts:47",
        r"^(\.\d+|\d+(\.\d*)?)(pt|em|ex|mu|px|in|cm|mm)$",
        r"",
    ),
    (
        r"bbox/BboxConfiguration.ts:70",
        r"^([a-z0-9]+|#[0-9a-f]{6}|#[0-9a-f]{3})$",
        r"i",
    ),
    (r"bbox/BboxConfiguration.ts:82", r"^[-a-z]+:", r"i"),
    (r"cases/CasesConfiguration.ts:194", r"^[a-z]+|.", r"i"),
    (r"cases/CasesConfiguration.ts:217", r"^\s*", r""),
    (r"color/ColorUtil.ts:51", r";", r""),
    (r"color/ColorUtil.ts:102", r";", r""),
    (r"color/ColorUtil.ts:131", r"\s*,\s*", r""),
    (r"color/ColorUtil.ts:143", r"^(\d+(\.\d*)?|\.\d+)$", r""),
    (r"color/ColorUtil.ts:176", r"\s*,\s*", r""),
    (r"color/ColorUtil.ts:188", r"^\d+$", r""),
    (
        r"color/ColorUtil.ts:219",
        r"^\s*(\d+(\.\d*)?|\.\d+)\s*$",
        r"",
    ),
    (r"empheq/EmpheqConfiguration.ts:63", r"=", r""),
    (r"empheq/EmpheqUtil.ts:268", r"\*$", r""),
    (r"enclose/EncloseConfiguration.ts:56", r",", r"g"),
    (
        r"extpfeil/ExtpfeilConfiguration.ts:47",
        r"^\\([a-z]+|.)$",
        r"i",
    ),
    (
        r"extpfeil/ExtpfeilConfiguration.ts:54",
        r"^(\d+),(\d+)$",
        r"",
    ),
    (
        r"extpfeil/ExtpfeilConfiguration.ts:61",
        r"^(\d+|0x[0-9A-F]+)$",
        r"i",
    ),
    (
        r"html/HtmlMethods.ts:35",
        r"[\u{FDD0}-\u{FDEF}\u{FFFE}\u{FFFF}\u{1FFFE}\u{1FFFF}\u{2FFFE}\u{2FFFF}\u{3FFFE}\u{3FFFF}\u{4FFFE}\u{4FFFF}\u{5FFFE}\u{5FFFF}\u{6FFFE}\u{6FFFF}\u{7FFFE}\u{7FFFF}\u{8FFFE}\u{8FFFF}\u{9FFFE}\u{9FFFF}\u{AFFFE}\u{AFFFF}\u{BFFFE}\u{BFFFF}\u{CFFFE}\u{CFFFF}\u{DFFFE}\u{DFFFF}\u{EFFFE}\u{EFFFF}\u{FFFFE}\u{FFFFF}\u{10FFFE}\u{10FFFF}]",
        r"u",
    ),
    (
        r"html/HtmlMethods.ts:46",
        r#"[\x00-\x1f\x7f-\x9f "'>/=]"#,
        r"",
    ),
    (r"mathtools/MathtoolsMethods.ts:131", r"^[ctb]$", r""),
    (r"mathtools/MathtoolsMethods.ts:639", r"\\delimsize", r"g"),
    (
        r"mathtools/MathtoolsUtil.ts:133",
        r"^[-+]?(?:\d+(?:\.\d*)?|\.\d+)$",
        r"",
    ),
    (
        r"mhchem/MhchemConfiguration.ts:66",
        r"\\underset{\\lower2mu{(.*?)}}{\\overset{(.*?)}{\\long(.*?)}}",
        r"g",
    ),
    (
        r"mhchem/MhchemConfiguration.ts:68",
        r"\\overset{(.*?)}{\\long(.*?)}",
        r"g",
    ),
    (
        r"mhchem/MhchemConfiguration.ts:71",
        r"\\rlap\{\\lower\.1em\{-\}\}\\raise\.1em\{\\tripledash\}",
        r"g",
    ),
    (
        r"mhchem/MhchemConfiguration.ts:75",
        r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise\.2em\{\\tripledash\}\}-",
        r"g",
    ),
    (
        r"mhchem/MhchemConfiguration.ts:79",
        r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise.2em\{-\}\}\\tripledash",
        r"g",
    ),
    (
        r"mhchem/MhchemConfiguration.ts:88",
        r"\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))",
        r"g",
    ),
    (r"newcommand/NewcommandUtil.ts:84", r"^(.|[a-z]+)$", r"i"),
    (r"newcommand/NewcommandUtil.ts:109", r"^[0-9]+$", r""),
    (r"newcommand/NewcommandUtil.ts:146", r"^[1-9]$", r""),
    (r"newcommand/NewcommandUtil.ts:170", r"^ +", r""),
    (r"newcommand/NewcommandUtil.ts:231", r"[a-z]+|.", r"i"),
    (r"newcommand/NewcommandUtil.ts:264", r"\\[a-z]+$", r"i"),
    (r"newcommand/NewcommandUtil.ts:265", r"[a-z]", r"i"),
    (r"noerrors/NoErrorsConfiguration.ts:44", r"\n", r"g"),
    (
        r"require/RequireConfiguration.ts:231",
        r"[^_a-zA-Z0-9]",
        r"",
    ),
    (
        r"setoptions/SetOptionsConfiguration.ts:137",
        r"^\/(.*)\/([dgimsuvy]*)$",
        r"",
    ),
    (r"unicode/UnicodeConfiguration.ts:52", r" ", r"g"),
    (
        r"unicode/UnicodeConfiguration.ts:52",
        r"^(\d+(\.\d*)?|\.\d+),(\d+(\.\d*)?|\.\d+)$",
        r"",
    ),
    (r"unicode/UnicodeConfiguration.ts:60", r";", r""),
    (r"unicode/UnicodeConfiguration.ts:67", r"^0x", r""),
    (
        r"unicode/UnicodeConfiguration.ts:68",
        r"^(x[0-9A-Fa-f]+|[0-9]+)$",
        r"",
    ),
    (r"unicode/UnicodeConfiguration.ts:75", r"^x", r""),
    (
        r"unicode/UnicodeConfiguration.ts:113",
        r"^[0-9A-F]{1,6}$",
        r"",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:139",
        r"^'([0-7]{1,7}) ?",
        r"u",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:144",
        r#"^"([0-9A-F]{1,6}) ?"#,
        r"",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:151",
        r"^`(?:(\\\S)|(.))",
        r"u",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:170",
        r"^([0-9]{1,7}) ?",
        r"",
    ),
    (r"verb/VerbConfiguration.ts:59", r" ", r"g"),
];

/// The regular expressions MathJax makes as it runs (`new RegExp`), made
/// from their templates with each value the code gives them: where the
/// template is, the source, the flags.
#[cfg(test)]
pub(crate) const MADE: &[(&str, &str, &str)] = &[
    // `Entry`'s end of mathtools' starred cases (`casesEnv`).
    ("base/BaseMethods.ts:1639", r"^\\end\s*\{cases\*\}", ""),
    ("base/BaseMethods.ts:1639", r"^\\end\s*\{dcases\*\}", ""),
    ("base/BaseMethods.ts:1639", r"^\\end\s*\{rcases\*\}", ""),
    ("base/BaseMethods.ts:1639", r"^\\end\s*\{drcases\*\}", ""),
];

/// MathJax's regular expressions that are not compiled: where each is,
/// its source (for a `new RegExp`, its arguments), and why.
#[cfg(test)]
pub(crate) const NOT_COMPILED: &[(&str, &str, &str)] = &[
    (
        r"FilterUtil.ts:185",
        r" ",
        r"MathML attributes (keep-attrs): the AST has none",
    ),
    (
        r"FindTeX.ts:139",
        r"parts.join('|'), 'g'",
        r"finding TeX in a page: formula-core is given formulas",
    ),
    (
        r"FindTeX.ts:164",
        r"(endp || quotePattern(end)) + '|\\\\(?:[a-zA-Z]|.)|[{}]', 'g'",
        r"finding TeX in a page: formula-core is given formulas",
    ),
    (
        r"ParseOptions.ts:53",
        r"^[\u0391-\u03A9\u03F4]",
        r"mathStyle's variants: letters are set as TeX sets them (node_factory::typed_char)",
    ),
    (
        r"ParseOptions.ts:59",
        r"^[a-z]",
        r"mathStyle's variants: letters are set as TeX sets them (node_factory::typed_char)",
    ),
    (
        r"ParseOptions.ts:234",
        r",",
        r"MathML node lists (in-lists): the AST has none",
    ),
    (
        r"ParseUtil.ts:842",
        r",",
        r"MathML node lists (in-lists): the AST has none",
    ),
    (
        r"ParseUtil.ts:929",
        r"[a-zA-Z\u0370-\u03F0]",
        r"mathStyle's variants (isLatinOrGreekChar): letters are set as TeX sets them",
    ),
    (
        r"ParseMethods.ts:90",
        r"[{}]",
        r"TeX sets each digit and `{,}` as atoms of their own (see the departures), so the braces are kept",
    ),
    (
        r"ParseUtil.ts:76",
        r"^[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:e[-+]?\d+)?$",
        r"KeyValueTypes.number: no option of the ported packages takes it",
    ),
    (
        r"ParseUtil.ts:81",
        r"^[-+]?\d+$",
        r"KeyValueTypes.integer: no option of the ported packages takes it",
    ),
    (
        r"ParseUtil.ts:605",
        r"^ +",
        r"internalText's no-break spaces at the ends, for MathML: the AST keeps the spaces",
    ),
    (
        r"ParseUtil.ts:606",
        r" +$",
        r"internalText's no-break spaces at the ends, for MathML: the AST keeps the spaces",
    ),
    (
        r"Tags.ts:410",
        r"\s",
        r"MathML ids (mjx-eqn:): formula-core makes none",
    ),
    (
        r"Tags.ts:572",
        r"^(\(|\[|\{)(.*)(\}|\]|\))$",
        r"tags are numbered and set when a document is laid out (TagSpec), not parsed into MathML",
    ),
    (
        r"TexParser.ts:634",
        r"(?:^|[^\\])(?:\\\\)*\\\s+$",
        r"data-latex attributes (trimTex): the AST keeps where each node was typed",
    ),
    (
        r"TexParser.ts:793",
        r"[a-zA-Z]$",
        r"data-latex attributes (composeBracedContent): the AST keeps where each node was typed",
    ),
    (
        r"TexParser.ts:793",
        r"^[a-zA-Z]",
        r"data-latex attributes (composeBracedContent): the AST keeps where each node was typed",
    ),
    (
        r"UnitUtil.ts:27",
        r".",
        r"dimenEnd: TeX's dimensions (signs, bp, dd, cc, sp) are read by unit_util::match_dimen (see the departures)",
    ),
    (
        r"UnitUtil.ts:28",
        r".",
        r"dimenRest: TeX's dimensions (signs, bp, dd, cc, sp) are read by unit_util::match_dimen (see the departures)",
    ),
    (
        r"UnitUtil.ts:157",
        r"\.?0+$",
        r"UnitUtil.em, MathML's em strings: lengths are AST lengths",
    ),
    (
        r"ams/AmsConfiguration.ts:62",
        r"^[-*a-zA-Z0-9]+",
        r"multiLetterIdentifiers: TeX sets each letter, and \operatorname's name is an operator name",
    ),
    (
        r"ams/AmsMethods.ts:298",
        r"r",
        r"MathML columnalign: the AST's layout has the columns' alignment",
    ),
    (
        r"ams/AmsMethods.ts:299",
        r"l",
        r"MathML columnalign: the AST's layout has the columns' alignment",
    ),
    (
        r"ams/AmsMethods.ts:300",
        r"c",
        r"MathML columnalign: the AST's layout has the columns' alignment",
    ),
    (
        r"base/BaseConfiguration.ts:227",
        r"^[a-zA-Z]+",
        r"multiLetterIdentifiers: TeX sets each letter of \mathrm and friends",
    ),
    (
        r"base/BaseConfiguration.ts:233",
        r"#.*$",
        r"the page's base URL: formula-core has no page",
    ),
    (
        r"base/BaseItems.ts:1257",
        r"^([^]*?)([&{}]|\\\\|\\(?:begin|end)\s*\{array\}|\\cr|\\)",
        r"getEntry: TeX's cells, where any environment nests, comments and \verb are skipped and \cr is a whole control word (see the departures)",
    ),
    (
        r"base/BaseItems.ts:1292",
        r"^(?:\s*\\(?:h(?:dash)?line|hfil{1,3}|rowcolor\s*\{.*?\}))+",
        r"TeX's \hline, \hdashline, \hfil and \rowcolor, whole control words (see the departures)",
    ),
    (
        r"base/BaseItems.ts:1395",
        r" ",
        r"MathML rowlines: the AST's arrays have their lines",
    ),
    (
        r"base/BaseItems.ts:1408",
        r" ",
        r"MathML rowspacing: the AST's arrays have their row gaps",
    ),
    (
        r"base/BaseItems.ts:1423",
        r" ",
        r"MathML rowspacing: the AST's arrays have their row gaps",
    ),
    (
        r"base/BaseItems.ts:1471",
        r" ",
        r"MathML columnalign: the AST's arrays have their columns' alignment",
    ),
    (
        r"base/BaseItems.ts:1529",
        r" ",
        r"MathML column attributes: the AST's arrays have their columns",
    ),
    (
        r"base/BaseItems.ts:1544",
        r" ",
        r"MathML columnalign (indentshift): the AST's arrays have their columns' alignment",
    ),
    (
        r"base/BaseMappings.ts:39",
        r"[a-z]",
        r"the letter map is base's config's, of initialLetter",
    ),
    (
        r"base/BaseMappings.ts:44",
        r"[0-9.,]",
        r"the digit map is base's config's, of initialDigit",
    ),
    (
        r"base/BaseMethods.ts:929",
        r"^\s*\\rm\s+([a-zA-Z0-9 ]+)$",
        r"\mathop{\rm ...}: TeX parses the argument as math, \rm a font switch in it",
    ),
    (
        r"base/BaseMethods.ts:1347",
        r"^-",
        r"MathML mpadded attributes: the AST's rule has its raise as a length",
    ),
    (
        r"base/BaseMethods.ts:1368",
        r"(\.\d\d\d).+",
        r"MathML em strings: \big's sizes are numbers (amsmath's)",
    ),
    (
        r"base/BaseMethods.ts:1639",
        r"\*",
        r"applied to the environments' names when the program is built (MADE)",
    ),
    (
        r"base/BaseMethods.ts:1815",
        r" ",
        r"MathML rowlines: the AST's arrays have their lines",
    ),
    (
        r"base/BaseMethods.ts:2127",
        r"[^clr]",
        r"MathML columnalign: the AST's layout has the columns' alignment",
    ),
    (
        r"base/BaseMethods.ts:2131",
        r"l",
        r"MathML columnalign: the AST's layout has the columns' alignment",
    ),
    (
        r"base/BaseMethods.ts:2132",
        r"r",
        r"MathML columnalign: the AST's layout has the columns' alignment",
    ),
    (
        r"base/BaseMethods.ts:2133",
        r"c",
        r"MathML columnalign: the AST's layout has the columns' alignment",
    ),
    (
        r"color/ColorMethods.ts:40",
        r"^.*?([a-z]*)$",
        r"the padding option's unit: \colorbox pads by \fboxsep, as LaTeX's color package (see the departures)",
    ),
    (
        r"empheq/EmpheqUtil.ts:219",
        r" ",
        r"MathML columnalign: the AST's layout has the columns",
    ),
    (
        r"empheq/EmpheqUtil.ts:226",
        r" ",
        r"MathML columnspacing: the AST's layout has the columns",
    ),
    (
        r"mathtools/MathtoolsMethods.ts:759",
        r":",
        r"the colons' TeX is a table (mt_colon), not made by replacing",
    ),
    (
        r"mathtools/MathtoolsMethods.ts:759",
        r"-",
        r"the colons' TeX is a table (mt_colon), not made by replacing",
    ),
    (
        r"mathtools/MathtoolsUtil.ts:118",
        r" ",
        r"MathML rowspacing: the AST's arrays have their row gaps",
    ),
    (
        r"mathtools/MathtoolsUtil.ts:136",
        r"^[-+]",
        r"the sign for a MathML string: the value is a number",
    ),
    (
        r"physics/PhysicsMethods.ts:53",
        r"^(b|B)i(g{1,2})$",
        r"physics.sty's xparse tests of \big and friends, token by token (see the departures)",
    ),
    (
        r"require/RequireConfiguration.ts:210",
        r"[^_a-zA-Z0-9]",
        r"the loader's path prefix: formula-core loads no files",
    ),
    (
        r"setoptions/SetOptionsConfiguration.ts:138",
        r"match[1], match[2]",
        r"options are not read as regular expressions (RegExpNotSupported, see the departures)",
    ),
    (
        r"tagformat/TagFormatConfiguration.ts:130",
        r"\s",
        r"MathML ids (mjx-eqn:): formula-core makes none",
    ),
    (
        r"texhtml/TexHtmlConfiguration.ts:51",
        r#"^tex-html(?: n="(\d+)")?>"#,
        r"allowTexHTML is refused: formula-core lays out no HTML",
    ),
    (
        r"texhtml/TexHtmlConfiguration.ts:118",
        r"<\/tex-html>",
        r"allowTexHTML is refused: formula-core lays out no HTML",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:54",
        r" ",
        r"the height and depth (HDsplit) are set aside: the AST has no font families",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:54",
        r",",
        r"the height and depth (HDsplit) are set aside: the AST has no font families",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:88",
        r"'",
        r"font families are set aside: the AST has none",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:90",
        r"bold",
        r"font families are set aside: the AST has none",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:93",
        r"italic|-mathit",
        r"font families are set aside: the AST has none",
    ),
    (
        r"unicode/UnicodeConfiguration.ts:185",
        r"[A-Za-z]",
        r"\char's character is put back in the input and read as typed",
    ),
];

/// mhchem's patterns that the code uses by their sources, besides those
/// of `mhchem::parser::REGEXP_PATTERNS`.
#[cfg(test)]
const MHCHEM: &[(&str, &str)] = &[
    (r"^\\[a-zA-Z]+\{", ""),
    (
        r"^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))?(\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))\))?(?:(?:([eE])|\s*(\*|x|\\times|\u00D7)\s*10\^)([+\-]?[0-9]+|\{[+\-]?[0-9]+\}))?",
        "",
    ),
    (r"^\([a-z]{1,3}(?=[\),])", ""),
    (r"^($|[\s,;\)\]\}])", ""),
    (r"^(?:\((?:\\ca\s?)?\$[amothc]\$\))", ""),
    (r"^(?=\{)", ""),
    (
        r"^(?:(?:(?:\([+\-]?[0-9]+\/[0-9]+\)|[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+|[+\-]?[0-9]+[.,][0-9]+|[+\-]?\.[0-9]+|[+\-]?[0-9]+)(?:[a-z](?=\s*[A-Z]))?)|[+\-]?[a-z](?=\s*[A-Z])|\+(?!\s))",
        "",
    ),
    (
        r"^\$(?:\(?[+\-]?(?:[0-9]*[a-z]?[+\-])?[0-9]*[a-z](?:[+\-][0-9]*[a-z]?)?\)?|\+|-)\$$",
        "",
    ),
    (r"^\([a-z]+\)$", ""),
    (
        r"^(?:[a-z]|(?:[0-9\ \+\-\,\.\(\)]+[a-z])+[0-9\ \+\-\,\.\(\)]*|(?:[a-z][0-9\ \+\-\,\.\(\)]+)+[a-z]?)$",
        "",
    ),
    (r"^[+\-]", ""),
    (
        r"^([0-9]+|\$[a-z]\$|[a-z])\/([0-9]+)(\$[a-z]\$|[a-z])?$",
        "",
    ),
    (r"^[1-9][0-9]*$", ""),
    (r"[,.]", ""),
    (r"\u00B0C|\^oC|\^{o}C", "g"),
    (r"\u00B0F|\^oF|\^{o}F", "g"),
    (r"[\^_]", ""),
];

#[allow(clippy::all, clippy::pedantic)]
mod data {
    // The helpers generated code may call.
    #[allow(unused_imports)]
    use super::super::{
        Back, RegExp, Span, St, Trail, back, is_dot, is_js_space, is_word, next_char, past_run,
        search_char, search_with,
    };

    include!("data.rs");
}

/// Whether `a` and `b` are the same text (`==`, in a constant).
pub(crate) const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The pattern `source` with `flags`, compiled. Used in a constant, it is
/// found when the program is compiled, and a pattern not listed here is
/// an error then.
pub(crate) const fn compiled_with(source: &str, flags: &str) -> &'static RegExp {
    let mut i = 0;
    while i < data::ALL.len() {
        if same(data::ALL[i].0, source) && same(data::ALL[i].1, flags) {
            return &data::ALL[i].2;
        }
        i += 1;
    }
    // In the tests, a pattern not yet in `data.rs` matches nothing, so
    // that the test that writes `data.rs` builds; the program does not.
    #[cfg(test)]
    {
        &MISSING
    }
    #[cfg(not(test))]
    panic!("a pattern not listed in regexp::sources (add it, and regenerate data.rs)")
}

/// What a pattern not yet in `data.rs` is in the tests: one that matches
/// nothing.
#[cfg(test)]
static MISSING: RegExp = RegExp {
    at: |_, _, _| false,
    groups: 0,
    anchored: true,
    global: false,
    required: &[],
    search: |_, _, _, _| None,
};

/// The pattern `source` (without flags), compiled: see [`compiled_with`].
pub(crate) const fn compiled(source: &str) -> &'static RegExp {
    compiled_with(source, "")
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use super::super::tree::Tree;
    use super::super::{Search, Span};
    use super::*;
    use crate::tex::mhchem::parser::REGEXP_PATTERNS;

    /// Every pattern (its source and flags), each once.
    fn all() -> Vec<(&'static str, &'static str)> {
        let mut all: Vec<(&str, &str)> = Vec::new();
        for p in REGEXP_PATTERNS
            .iter()
            .map(|(_, s)| (*s, ""))
            .chain(MHCHEM.iter().copied())
            .chain(MATHJAX.iter().map(|(_, s, f)| (*s, *f)))
            .chain(MADE.iter().map(|(_, s, f)| (*s, *f)))
        {
            if !all.contains(&p) {
                all.push(p);
            }
        }
        all
    }

    /// What `data.rs` should hold.
    fn generate() -> String {
        let all = all();
        let mut out = String::from(
            "// The regular expressions, compiled (`sources.rs`), made by\n\
             // `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexp::sources`;\n\
             // do not edit.\n\n\
             /// Each pattern's source and flags, and the pattern compiled.\n\
             pub(super) const ALL: &[(&str, &str, RegExp)] = &[\n",
        );
        for (n, (src, flags)) in all.iter().enumerate() {
            let tree = Tree::new(src, flags);
            writeln!(
                out,
                "    ({src:?}, {flags:?}, {}),",
                tree.regexp_rust(&format!("r{n}"))
            )
            .expect("a string");
        }
        out.push_str("];\n");
        for (n, (src, flags)) in all.iter().enumerate() {
            writeln!(out, "\n// /{src}/{flags}").expect("a string");
            out.push_str(&Tree::new(src, flags).to_rust(&format!("r{n}")));
        }
        out
    }

    #[test]
    fn regexps_are_current() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/tex/regexp/data.rs");
        let generated = generate();
        if std::env::var_os("FORMULA_CORE_UPDATE_REGEXPS").is_some() {
            std::fs::write(path, &generated).expect("data.rs is written");
            return;
        }
        let current = std::fs::read_to_string(path).expect("data.rs is read");
        assert!(
            current == generated,
            "data.rs is not current: run \
             FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexp::sources"
        );
    }

    /// Inputs for a pattern: the formulas of the cases and their ends, and
    /// strings of the pattern's own characters.
    fn inputs(src: &str, cases: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for case in cases {
            for (i, _) in case.char_indices() {
                out.push(case[i..].to_string());
            }
            out.push(String::new());
        }
        // Repetitions in repetitions, which random inputs rarely match more
        // than once (TexError's plural forms).
        out.extend(
            [
                "%{a:%1|one}",
                "x%{ab:%12|one|%{2}s|%%|}y%1",
                "%{a:%1|%{1}|}}",
            ]
            .map(String::from),
        );
        let mut chars: Vec<char> = src.chars().filter(|c| *c != '\\').collect();
        let cased: Vec<char> = chars
            .iter()
            .flat_map(|c| c.to_uppercase().chain(c.to_lowercase()))
            .collect();
        chars.extend(cased);
        chars.extend([
            'a', 'Z', '0', '9', ' ', '\\', '{', '}', '$', '\u{3b1}', '\n',
        ]);
        chars.sort_unstable();
        chars.dedup();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for _ in 0..3000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let len = (seed % 14) as usize;
            let mut s = String::new();
            for k in 0..len {
                let x = seed.rotate_left(5 * k as u32 + 3);
                s.push(chars[(x % chars.len() as u64) as usize]);
            }
            out.push(s);
        }
        out
    }

    #[test]
    fn compiled_patterns_match_as_their_trees() {
        let cases: Vec<String> = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/testdata/mhchem/cases.tsv"
        ))
        .expect("cases.tsv is read")
        .lines()
        .filter_map(|l| l.split('\t').nth(1).map(str::to_string))
        .collect();
        let mut checked = 0usize;
        for (n, (src, flags)) in all().into_iter().enumerate() {
            let (tree, compiled) = (Tree::new(src, flags), &data::ALL[n].2);
            assert_eq!((data::ALL[n].0, data::ALL[n].1), (src, flags));
            for input in inputs(src, &cases) {
                // The search (which skips runs that cannot start a match)
                // finds the first place a match starts, and its spans.
                let first = input
                    .char_indices()
                    .map(|(i, _)| i)
                    .chain([input.len()])
                    .take(if compiled.anchored { 1 } else { usize::MAX })
                    .find_map(|i| Search::spans_at(&tree, &input, i));
                assert_eq!(
                    Search::find(compiled, &input),
                    first,
                    "/{src}/ in {input:?}"
                );
                for (i, _) in input.char_indices().chain([(input.len(), ' ')]) {
                    let mut a = [None; 8];
                    let mut b = [None; 8];
                    let found = Search::at(&tree, &input, i, &mut a);
                    assert_eq!(
                        (found, a),
                        (compiled.at(&input, i, &mut b), b as [Span; 8]),
                        "/{src}/ at {i} of {input:?}"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 1_000_000, "{checked} matches");
    }

    #[test]
    fn repetitions_of_groups_match_long_inputs_on_a_small_stack() {
        // Without a call per iteration: as deep as the input is long, the
        // stack would overflow (in WebAssembly, whose stack cannot grow).
        let thread = std::thread::Builder::new()
            .stack_size(64 << 10)
            .spawn(|| {
                let find = |src: &str, flags: &str| {
                    &data::ALL
                        .iter()
                        .find(|(s, f, _)| (*s, *f) == (src, flags))
                        .expect("a pattern")
                        .2
                };
                let n = 100_000;
                let pairs = find(r"(^|[^\\])(\\\\)*\\[a-z]+$", "i");
                let mut spans = [None; 3];
                let input = format!("a{}\\b", "\\\\".repeat(n));
                assert!(pairs.at(&input, 0, &mut spans));
                assert_eq!(spans[2], Some((2 * n - 1, 2 * n + 1)));
                // Failing, every iteration backtracked.
                assert!(!pairs.at(&format!("a{}", "\\\\".repeat(n)), 0, &mut []));
                let thousands = find(r"^(?:[0-9]+(?:\{,\}[0-9]{3})*(?:\.[0-9]*)?|\.[0-9]+)", "");
                let input = format!("1{}", "{,}000".repeat(n));
                assert!(thousands.at(&input, 0, &mut spans));
                assert_eq!(spans[0], Some((0, input.len())));
            })
            .expect("a thread");
        thread.join().expect("no overflow");
    }

    #[test]
    fn repetitions_of_groups_go_back_only_as_far_as_they_must() {
        // TexError's plural forms, a `%` either `%.` or `[^}]`: the ways
        // the repetitions can end double with each two, but the first
        // way that ends the match is the one found, as JavaScript finds
        // it, without the others (an odd `%` then takes the first `}`, as
        // in JavaScript).
        let (_, _, forms) = data::ALL
            .iter()
            .find(|(s, _, _)| s.starts_with(r"%(\d+|\{\d+\}|"))
            .expect("TexError's pattern");
        for n in [40, 41, 10_000] {
            let input = format!("%{{a:%1|{}}}}}x", "%".repeat(n));
            let mut spans = [None; 2];
            assert!(forms.at(&input, 0, &mut spans));
            assert_eq!(spans[0], Some((0, input.len() - 2 + n % 2)));
        }
    }

    /// A pattern (its tree, whose search the generated one is), counting
    /// the tries of [`Search::at`].
    struct Counted(Tree, std::cell::Cell<usize>);

    impl Search for Counted {
        fn groups(&self) -> usize {
            self.0.groups()
        }
        fn global(&self) -> bool {
            self.0.global()
        }
        fn anchored(&self) -> bool {
            self.0.anchored()
        }
        fn required(&self) -> &'static [&'static str] {
            self.0.required()
        }
        fn at(&self, input: &str, i: usize, out: &mut [Span]) -> bool {
            self.1.set(self.1.get() + 1);
            Search::at(&self.0, input, i, out)
        }
        fn start_from(
            &self,
            input: &str,
            from: usize,
            last: usize,
            out: &mut [Span],
        ) -> Option<usize> {
            let at = |s: &str, i: usize, out: &mut [Span]| self.at(s, i, out);
            super::super::search_with(input, from, last, out, self.anchored(), at, |s, i| {
                self.0.next(s, i)
            })
        }
    }

    #[test]
    fn a_search_tries_a_run_that_cannot_start_a_match_once() {
        // `\s+$` read from each of n spaces before an `x` reads to the
        // `x` each time: n tries would take time quadratic in n.
        let re = Counted(Tree::new(r"\s+$", ""), std::cell::Cell::new(0));
        let input = format!("a{}x{}", " ".repeat(10_000), " ".repeat(3));
        assert_eq!(
            Search::find(&re, &input).map(|s| s[0]),
            Some(Some((10_002, 10_005)))
        );
        // (A failed try at the run's last space is a failed try at `x`.)
        assert_eq!(re.1.get(), 3, "tries: a, the run, the last run");
        let re = Counted(Tree::new(r"\s*,\s*", ""), std::cell::Cell::new(0));
        let input = format!("{}x,", " ".repeat(10_000));
        assert!(Search::test(&re, &input));
        assert_eq!(re.1.get(), 2, "tries: the run, the comma");
        // `split` searches as the other methods do.
        let re = Counted(Tree::new(r"\s*,\s*", ""), std::cell::Cell::new(0));
        let input = format!("0{}x,0", " ".repeat(10_000));
        assert_eq!(Search::split(&re, &input), [&input[..10_002], "0"]);
        assert_eq!(re.1.get(), 3, "tries: 0, the run, the comma (the last `,`)");
    }

    /// `testdata/regexp/mathjax.tsv`'s `\\`, `\t` and `\n` unescaped.
    fn unescape(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            match (c, c == '\\') {
                (_, true) => match chars.next() {
                    Some('t') => out.push('\t'),
                    Some('n') => out.push('\n'),
                    Some(c) => out.push(c),
                    None => out.push('\\'),
                },
                (c, false) => out.push(c),
            }
        }
        out
    }

    #[test]
    fn every_mathjax_regexp_is_compiled_or_said_why_not() {
        let tsv = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/testdata/regexp/mathjax.tsv"
        ))
        .expect("mathjax.tsv is read");
        let mut theirs: Vec<(String, String, String)> = Vec::new();
        let mut made = Vec::new();
        for line in tsv.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            theirs.push((f[0].to_string(), unescape(f[2]), unescape(f[3])));
            made.push(f[1] == "new");
        }
        let mut missing = Vec::new();
        for ((site, src, flags), made) in theirs.iter().zip(&made) {
            // A `new RegExp`: compiled as it is made (`MADE`).
            let compiled = if *made {
                MADE.iter().any(|(s, _, _)| s == site)
            } else {
                MATHJAX
                    .iter()
                    .any(|(s, r, f)| s == site && r == src && f == flags)
            };
            let not = NOT_COMPILED.iter().any(|(s, r, _)| s == site && r == src);
            assert!(!(compiled && not), "{site} /{src}/ is listed twice");
            if !compiled && !not {
                missing.push(format!("{site}\t/{src}/{flags}"));
            }
        }
        let known = |site: &str, src: &str| theirs.iter().any(|(s, r, _)| s == site && r == src);
        for (site, src, _) in MATHJAX {
            assert!(known(site, src), "{site} /{src}/ is not MathJax's");
        }
        for (site, src, _) in NOT_COMPILED {
            assert!(known(site, src), "{site} /{src}/ is not MathJax's");
        }
        for (site, src, _) in MADE {
            assert!(
                theirs
                    .iter()
                    .zip(&made)
                    .any(|((s, _, _), m)| s == site && *m),
                "{site} /{src}/ is not made by MathJax"
            );
        }
        assert!(
            missing.is_empty(),
            "{} of MathJax's regexps are neither compiled nor said why not:\n{}",
            missing.len(),
            missing.join("\n")
        );
    }
}
