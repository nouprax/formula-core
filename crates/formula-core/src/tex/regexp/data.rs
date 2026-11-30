// The regular expressions, compiled (`sources.rs`), made by
// `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexp::sources`;
// do not edit.

/// Each pattern's source and flags, and the pattern compiled.
pub(super) const ALL: &[(&str, &str, RegExp)] = &[
    ("^$", "", RegExp { at: r0::at, groups: 0, anchored: true, global: false, required: &[], search: r0::search }),
    ("^.", "", RegExp { at: r1::at, groups: 0, anchored: true, global: false, required: &[], search: r1::search }),
    ("^\\s", "", RegExp { at: r2::at, groups: 0, anchored: true, global: false, required: &[], search: r2::search }),
    ("^\\s(?=[A-Z\\\\$])", "", RegExp { at: r3::at, groups: 0, anchored: true, global: false, required: &[], search: r3::search }),
    ("^\\s$", "", RegExp { at: r4::at, groups: 0, anchored: true, global: false, required: &[], search: r4::search }),
    ("^[a-z]", "", RegExp { at: r5::at, groups: 0, anchored: true, global: false, required: &[], search: r5::search }),
    ("^x", "", RegExp { at: r6::at, groups: 0, anchored: true, global: false, required: &["x"], search: r6::search }),
    ("^x$", "", RegExp { at: r7::at, groups: 0, anchored: true, global: false, required: &["x"], search: r7::search }),
    ("^i$", "", RegExp { at: r8::at, groups: 0, anchored: true, global: false, required: &["i"], search: r8::search }),
    ("^(?:[a-zA-Z\\u03B1-\\u03C9\\u0391-\\u03A9?@]|(?:\\\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\\s+|\\{\\}|(?![a-zA-Z]))))+", "", RegExp { at: r9::at, groups: 0, anchored: true, global: false, required: &[], search: r9::search }),
    ("^\\\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\\s+|\\{\\}|(?![a-zA-Z]))", "", RegExp { at: r10::at, groups: 0, anchored: true, global: false, required: &["\\"], search: r10::search }),
    ("^(?:([a-z])(?:$|[^a-zA-Z]))$", "", RegExp { at: r11::at, groups: 1, anchored: true, global: false, required: &[], search: r11::search }),
    ("^\\$(?:([a-z])(?:$|[^a-zA-Z]))\\$$", "", RegExp { at: r12::at, groups: 1, anchored: true, global: false, required: &["$", "$"], search: r12::search }),
    ("^(?:\\$?[\\u03B1-\\u03C9]\\$?|\\$?\\\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega)\\s*\\$?)(?:\\s+|\\{\\}|(?![a-zA-Z]))$", "", RegExp { at: r13::at, groups: 0, anchored: true, global: false, required: &[], search: r13::search }),
    ("^[0-9]+", "", RegExp { at: r14::at, groups: 0, anchored: true, global: false, required: &[], search: r14::search }),
    ("^[+\\-]?(?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+))", "", RegExp { at: r15::at, groups: 0, anchored: true, global: false, required: &[], search: r15::search }),
    ("^[+\\-]?[0-9]+(?:[.,][0-9]+)?", "", RegExp { at: r16::at, groups: 0, anchored: true, global: false, required: &[], search: r16::search }),
    ("^(\\+\\-|\\+\\/\\-|\\+|\\-|\\\\pm\\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+)?)\\^([+\\-]?[0-9]+|\\{[+\\-]?[0-9]+\\})", "", RegExp { at: r17::at, groups: 3, anchored: true, global: false, required: &["^"], search: r17::search }),
    ("^_\\{(\\([a-z]{1,3}\\))\\}", "", RegExp { at: r18::at, groups: 1, anchored: true, global: false, required: &["_{", "}"], search: r18::search }),
    ("^(?:\\\\\\{|\\[|\\()", "", RegExp { at: r19::at, groups: 0, anchored: true, global: false, required: &[], search: r19::search }),
    ("^(?:\\)|\\]|\\\\\\})", "", RegExp { at: r20::at, groups: 0, anchored: true, global: false, required: &[], search: r20::search }),
    ("^[,;]\\s*", "", RegExp { at: r21::at, groups: 0, anchored: true, global: false, required: &[], search: r21::search }),
    ("^[,;]", "", RegExp { at: r22::at, groups: 0, anchored: true, global: false, required: &[], search: r22::search }),
    ("^[.]", "", RegExp { at: r23::at, groups: 0, anchored: true, global: false, required: &[], search: r23::search }),
    ("^([.\\u22C5\\u00B7\\u2022]|[*])\\s*", "", RegExp { at: r24::at, groups: 1, anchored: true, global: false, required: &[], search: r24::search }),
    ("^\\.\\.\\.(?=$|[^.])", "", RegExp { at: r25::at, groups: 0, anchored: true, global: false, required: &["..."], search: r25::search }),
    ("^\\^([0-9]+|[^\\\\_])", "", RegExp { at: r26::at, groups: 1, anchored: true, global: false, required: &["^"], search: r26::search }),
    ("^\\^(\\\\[a-zA-Z]+)\\s*", "", RegExp { at: r27::at, groups: 1, anchored: true, global: false, required: &["^"], search: r27::search }),
    ("^\\^(-?\\d+)", "", RegExp { at: r28::at, groups: 1, anchored: true, global: false, required: &["^"], search: r28::search }),
    ("^'", "", RegExp { at: r29::at, groups: 0, anchored: true, global: false, required: &["'"], search: r29::search }),
    ("^_([+\\-]?[0-9]+|[^\\\\])", "", RegExp { at: r30::at, groups: 1, anchored: true, global: false, required: &["_"], search: r30::search }),
    ("^_(\\\\[a-zA-Z]+)\\s*", "", RegExp { at: r31::at, groups: 1, anchored: true, global: false, required: &["_"], search: r31::search }),
    ("^(?:\\^(?=_)|\\_(?=\\^)|[\\^_]$)", "", RegExp { at: r32::at, groups: 0, anchored: true, global: false, required: &[], search: r32::search }),
    ("^\\{\\}(?=\\^)", "", RegExp { at: r33::at, groups: 0, anchored: true, global: false, required: &["{}"], search: r33::search }),
    ("^\\{\\}", "", RegExp { at: r34::at, groups: 0, anchored: true, global: false, required: &["{}"], search: r34::search }),
    ("^[=<>]", "", RegExp { at: r35::at, groups: 0, anchored: true, global: false, required: &[], search: r35::search }),
    ("^[#\\u2261]", "", RegExp { at: r36::at, groups: 0, anchored: true, global: false, required: &[], search: r36::search }),
    ("^\\+", "", RegExp { at: r37::at, groups: 0, anchored: true, global: false, required: &["+"], search: r37::search }),
    ("^-(?=[\\s_},;\\]/]|$|\\([a-z]+\\))", "", RegExp { at: r38::at, groups: 0, anchored: true, global: false, required: &["-"], search: r38::search }),
    ("^-(?=[0-9])", "", RegExp { at: r39::at, groups: 0, anchored: true, global: false, required: &["-"], search: r39::search }),
    ("^-(?=(?:[spd]|sp)(?:$|[\\s,;\\)\\]\\}]))", "", RegExp { at: r40::at, groups: 0, anchored: true, global: false, required: &["-"], search: r40::search }),
    ("^-", "", RegExp { at: r41::at, groups: 0, anchored: true, global: false, required: &["-"], search: r41::search }),
    ("^(?:\\\\pm|\\$\\\\pm\\$|\\+-|\\+\\/-)", "", RegExp { at: r42::at, groups: 0, anchored: true, global: false, required: &[], search: r42::search }),
    ("^(?:\\+|(?:[\\-=<>]|<<|>>|\\\\approx|\\$\\\\approx\\$)(?=\\s|$|-?[0-9]))", "", RegExp { at: r43::at, groups: 0, anchored: true, global: false, required: &[], search: r43::search }),
    ("^(?:v|\\(v\\)|\\^|\\(\\^\\))(?=$|[\\s,;\\)\\]\\}])", "", RegExp { at: r44::at, groups: 0, anchored: true, global: false, required: &[], search: r44::search }),
    ("^(?:<->|<-->|->|<-|<=>>|<<=>|<=>|[\\u2192\\u27F6\\u21CC])", "", RegExp { at: r45::at, groups: 0, anchored: true, global: false, required: &[], search: r45::search }),
    ("^[CMT](?=\\[)", "", RegExp { at: r46::at, groups: 0, anchored: true, global: false, required: &[], search: r46::search }),
    ("^(&|\\\\\\\\|\\\\hline)\\s*", "", RegExp { at: r47::at, groups: 1, anchored: true, global: false, required: &[], search: r47::search }),
    ("^(?:\\\\[,\\ ;:])", "", RegExp { at: r48::at, groups: 0, anchored: true, global: false, required: &[], search: r48::search }),
    ("^\\\\ca(?:\\s+|(?![a-zA-Z]))", "", RegExp { at: r49::at, groups: 0, anchored: true, global: false, required: &["\\ca"], search: r49::search }),
    ("^(?:\\\\[a-zA-Z]+\\s*|\\\\[_&{}%])", "", RegExp { at: r50::at, groups: 0, anchored: true, global: false, required: &[], search: r50::search }),
    ("^(?:[0-9]{1,2}[spdfgh]|[0-9]{0,2}sp)(?=$|[^a-zA-Z])", "", RegExp { at: r51::at, groups: 0, anchored: true, global: false, required: &[], search: r51::search }),
    ("^[\\/~|]", "", RegExp { at: r52::at, groups: 0, anchored: true, global: false, required: &[], search: r52::search }),
    ("^(?:[+-][IVX]+|(?:\\\\pm|\\$\\\\pm\\$|\\+-|\\+\\/-)\\s*0)$", "", RegExp { at: r53::at, groups: 0, anchored: true, global: false, required: &[], search: r53::search }),
    ("^(?:[+-]?[IVX]+|(?:\\\\pm|\\$\\\\pm\\$|\\+-|\\+\\/-)\\s*0)$", "", RegExp { at: r54::at, groups: 0, anchored: true, global: false, required: &[], search: r54::search }),
    ("^[+\\-]?(?:[0-9]+|\\$[a-z]\\$|[a-z])\\/[0-9]+(?:\\$[a-z]\\$|[a-z])?$", "", RegExp { at: r55::at, groups: 0, anchored: true, global: false, required: &["/"], search: r55::search }),
    ("^(?:[A-Z][a-z]{0,2}|i)(?=,)", "", RegExp { at: r56::at, groups: 0, anchored: true, global: false, required: &[], search: r56::search }),
    ("^(?:pH|pOH|pC|pK|iPr|iBu)(?=$|[^a-zA-Z])", "", RegExp { at: r57::at, groups: 0, anchored: true, global: false, required: &[], search: r57::search }),
    ("^\\s*(\\/)\\s*", "", RegExp { at: r58::at, groups: 1, anchored: true, global: false, required: &[], search: r58::search }),
    ("^\\s*(\\/\\/)\\s*", "", RegExp { at: r59::at, groups: 1, anchored: true, global: false, required: &[], search: r59::search }),
    ("^\\s*[*.]\\s*", "", RegExp { at: r60::at, groups: 0, anchored: true, global: false, required: &[], search: r60::search }),
    ("^\\\\[a-zA-Z]+\\{", "", RegExp { at: r61::at, groups: 0, anchored: true, global: false, required: &["\\", "{"], search: r61::search }),
    ("^(\\+\\-|\\+\\/\\-|\\+|\\-|\\\\pm\\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+))?(\\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+))\\))?(?:(?:([eE])|\\s*(\\*|x|\\\\times|\\u00D7)\\s*10\\^)([+\\-]?[0-9]+|\\{[+\\-]?[0-9]+\\}))?", "", RegExp { at: r62::at, groups: 6, anchored: true, global: false, required: &[], search: r62::search }),
    ("^\\([a-z]{1,3}(?=[\\),])", "", RegExp { at: r63::at, groups: 0, anchored: true, global: false, required: &["("], search: r63::search }),
    ("^($|[\\s,;\\)\\]\\}])", "", RegExp { at: r64::at, groups: 1, anchored: true, global: false, required: &[], search: r64::search }),
    ("^(?:\\((?:\\\\ca\\s?)?\\$[amothc]\\$\\))", "", RegExp { at: r65::at, groups: 0, anchored: true, global: false, required: &[], search: r65::search }),
    ("^(?=\\{)", "", RegExp { at: r66::at, groups: 0, anchored: true, global: false, required: &[], search: r66::search }),
    ("^(?:(?:(?:\\([+\\-]?[0-9]+\\/[0-9]+\\)|[+\\-]?(?:[0-9]+|\\$[a-z]\\$|[a-z])\\/[0-9]+|[+\\-]?[0-9]+[.,][0-9]+|[+\\-]?\\.[0-9]+|[+\\-]?[0-9]+)(?:[a-z](?=\\s*[A-Z]))?)|[+\\-]?[a-z](?=\\s*[A-Z])|\\+(?!\\s))", "", RegExp { at: r67::at, groups: 0, anchored: true, global: false, required: &[], search: r67::search }),
    ("^\\$(?:\\(?[+\\-]?(?:[0-9]*[a-z]?[+\\-])?[0-9]*[a-z](?:[+\\-][0-9]*[a-z]?)?\\)?|\\+|-)\\$$", "", RegExp { at: r68::at, groups: 0, anchored: true, global: false, required: &["$", "$"], search: r68::search }),
    ("^\\([a-z]+\\)$", "", RegExp { at: r69::at, groups: 0, anchored: true, global: false, required: &["(", ")"], search: r69::search }),
    ("^(?:[a-z]|(?:[0-9\\ \\+\\-\\,\\.\\(\\)]+[a-z])+[0-9\\ \\+\\-\\,\\.\\(\\)]*|(?:[a-z][0-9\\ \\+\\-\\,\\.\\(\\)]+)+[a-z]?)$", "", RegExp { at: r70::at, groups: 0, anchored: true, global: false, required: &[], search: r70::search }),
    ("^[+\\-]", "", RegExp { at: r71::at, groups: 0, anchored: true, global: false, required: &[], search: r71::search }),
    ("^([0-9]+|\\$[a-z]\\$|[a-z])\\/([0-9]+)(\\$[a-z]\\$|[a-z])?$", "", RegExp { at: r72::at, groups: 3, anchored: true, global: false, required: &["/"], search: r72::search }),
    ("^[1-9][0-9]*$", "", RegExp { at: r73::at, groups: 0, anchored: true, global: false, required: &[], search: r73::search }),
    ("[,.]", "", RegExp { at: r74::at, groups: 0, anchored: false, global: false, required: &[], search: r74::search }),
    ("\\u00B0C|\\^oC|\\^{o}C", "g", RegExp { at: r75::at, groups: 0, anchored: false, global: true, required: &[], search: r75::search }),
    ("\\u00B0F|\\^oF|\\^{o}F", "g", RegExp { at: r76::at, groups: 0, anchored: false, global: true, required: &[], search: r76::search }),
    ("[\\^_]", "", RegExp { at: r77::at, groups: 0, anchored: false, global: false, required: &[], search: r77::search }),
    ("^\\s+", "", RegExp { at: r78::at, groups: 0, anchored: true, global: false, required: &[], search: r78::search }),
    ("([^\\\\\\s]|^)((?:\\\\\\\\)*(?:\\\\\\s)?)?\\s+$", "", RegExp { at: r79::at, groups: 2, anchored: false, global: false, required: &[], search: r79::search }),
    (" +", "g", RegExp { at: r80::at, groups: 0, anchored: false, global: true, required: &[], search: r80::search }),
    ("\\\\?[${}\\\\]|\\\\\\(|\\\\(?:eq)?ref\\s*\\{|\\\\U", "", RegExp { at: r81::at, groups: 0, anchored: false, global: false, required: &[], search: r81::search }),
    ("^(eq)?ref\\s*\\{", "", RegExp { at: r82::at, groups: 1, anchored: true, global: false, required: &["ref", "{"], search: r82::search }),
    ("[${}\\\\]", "", RegExp { at: r83::at, groups: 0, anchored: false, global: false, required: &[], search: r83::search }),
    ("^\\s*(?:([0-9A-F])|\\{\\s*([0-9A-F]+)\\s*\\})", "", RegExp { at: r84::at, groups: 2, anchored: true, global: false, required: &[], search: r84::search }),
    ("\\n+", "g", RegExp { at: r85::at, groups: 0, anchored: false, global: true, required: &[], search: r85::search }),
    ("[1-9]", "", RegExp { at: r86::at, groups: 0, anchored: false, global: false, required: &[], search: r86::search }),
    ("^[a-z]", "i", RegExp { at: r87::at, groups: 0, anchored: true, global: false, required: &[], search: r87::search }),
    ("(^|[^\\\\])(\\\\\\\\)*\\\\[a-z]+$", "i", RegExp { at: r88::at, groups: 2, anchored: false, global: false, required: &[], search: r88::search }),
    ("%(\\d+|\\{\\d+\\}|\\{[a-z]+:%\\d+(?:\\|(?:%\\{\\d+\\}|%.|[^}])*)+\\}|.)", "g", RegExp { at: r89::at, groups: 1, anchored: false, global: true, required: &["%"], search: r89::search }),
    ("^\\{([a-z]+):%(\\d+)\\|(.*)\\}$", "", RegExp { at: r90::at, groups: 3, anchored: true, global: false, required: &["{", ":%", "|", "}"], search: r90::search }),
    ("\\s", "", RegExp { at: r91::at, groups: 0, anchored: false, global: false, required: &[], search: r91::search }),
    ("^(([a-z]+) ?|[\\uD800-\\uDBFF].|.)", "i", RegExp { at: r92::at, groups: 2, anchored: true, global: false, required: &[], search: r92::search }),
    (",", "", RegExp { at: r93::at, groups: 0, anchored: false, global: false, required: &[","], search: r93::search }),
    ("\\\\$", "", RegExp { at: r94::at, groups: 0, anchored: false, global: false, required: &["\\"], search: r94::search }),
    (" $", "", RegExp { at: r95::at, groups: 0, anchored: false, global: false, required: &[" "], search: r95::search }),
    ("[-*]", "i", RegExp { at: r96::at, groups: 0, anchored: false, global: false, required: &[], search: r96::search }),
    ("[^0-9]", "", RegExp { at: r97::at, groups: 0, anchored: false, global: false, required: &[], search: r97::search }),
    ("[><VA.|=]", "", RegExp { at: r98::at, groups: 0, anchored: false, global: false, required: &[], search: r98::search }),
    ("^(?:[0-9]+(?:\\{,\\}[0-9]{3})*(?:\\.[0-9]*)?|\\.[0-9]+)", "", RegExp { at: r99::at, groups: 0, anchored: true, global: false, required: &[], search: r99::search }),
    ("[0-9.,]", "", RegExp { at: r100::at, groups: 0, anchored: false, global: false, required: &[], search: r100::search }),
    ("[a-zA-Z]", "", RegExp { at: r101::at, groups: 0, anchored: false, global: false, required: &[], search: r101::search }),
    ("^\\\\", "", RegExp { at: r102::at, groups: 0, anchored: true, global: false, required: &["\\"], search: r102::search }),
    ("\\s+", "g", RegExp { at: r103::at, groups: 0, anchored: false, global: true, required: &[], search: r103::search }),
    ("\\d", "", RegExp { at: r104::at, groups: 0, anchored: false, global: false, required: &[], search: r104::search }),
    ("&thinsp;", "", RegExp { at: r105::at, groups: 0, anchored: false, global: false, required: &["&thinsp;"], search: r105::search }),
    ("withdelims$", "", RegExp { at: r106::at, groups: 0, anchored: false, global: false, required: &["withdelims"], search: r106::search }),
    ("^\\\\above", "", RegExp { at: r107::at, groups: 0, anchored: true, global: false, required: &["\\above"], search: r107::search }),
    ("^\\\\atop", "", RegExp { at: r108::at, groups: 0, anchored: true, global: false, required: &["\\atop"], search: r108::search }),
    ("-?[0-9]+", "", RegExp { at: r109::at, groups: 0, anchored: false, global: false, required: &[], search: r109::search }),
    ("^([a-z]+)\\s*=\\s*('[^'\\n]*'|\"[^\"\\n]*\"|[^ ,\\n]*)[\\s\\n]*,?[\\s\\n]*", "i", RegExp { at: r110::at, groups: 2, anchored: true, global: false, required: &[], search: r110::search }),
    ("[\\s\\n=]", "", RegExp { at: r111::at, groups: 0, anchored: false, global: false, required: &[], search: r111::search }),
    ("^(['\"])(.*)\\1$", "", RegExp { at: r112::at, groups: 2, anchored: true, global: false, required: &[], search: r112::search }),
    ("^((\\\\cr)[^a-zA-Z]|\\\\\\\\)", "", RegExp { at: r113::at, groups: 2, anchored: true, global: false, required: &[], search: r113::search }),
    ("^\\s*\\\\text[^a-zA-Z]", "", RegExp { at: r114::at, groups: 0, anchored: true, global: false, required: &["\\text"], search: r114::search }),
    ("\\s+$", "", RegExp { at: r115::at, groups: 0, anchored: false, global: false, required: &[], search: r115::search }),
    ("^\\d+$", "", RegExp { at: r116::at, groups: 0, anchored: true, global: false, required: &[], search: r116::search }),
    ("\\\\", "", RegExp { at: r117::at, groups: 0, anchored: false, global: false, required: &["\\"], search: r117::search }),
    ("^([lcr]{1,3})?$", "", RegExp { at: r118::at, groups: 1, anchored: true, global: false, required: &[], search: r118::search }),
    ("^(\\.\\d+|\\d+(\\.\\d*)?)(pt|em|ex|mu|px|in|cm|mm)$", "", RegExp { at: r119::at, groups: 3, anchored: true, global: false, required: &[], search: r119::search }),
    ("^([a-z0-9]+|#[0-9a-f]{6}|#[0-9a-f]{3})$", "i", RegExp { at: r120::at, groups: 1, anchored: true, global: false, required: &[], search: r120::search }),
    ("^[-a-z]+:", "i", RegExp { at: r121::at, groups: 0, anchored: true, global: false, required: &[], search: r121::search }),
    ("^[a-z]+|.", "i", RegExp { at: r122::at, groups: 0, anchored: false, global: false, required: &[], search: r122::search }),
    ("^\\s*", "", RegExp { at: r123::at, groups: 0, anchored: true, global: false, required: &[], search: r123::search }),
    (";", "", RegExp { at: r124::at, groups: 0, anchored: false, global: false, required: &[";"], search: r124::search }),
    ("\\s*,\\s*", "", RegExp { at: r125::at, groups: 0, anchored: false, global: false, required: &[","], search: r125::search }),
    ("^(\\d+(\\.\\d*)?|\\.\\d+)$", "", RegExp { at: r126::at, groups: 2, anchored: true, global: false, required: &[], search: r126::search }),
    ("^\\s*(\\d+(\\.\\d*)?|\\.\\d+)\\s*$", "", RegExp { at: r127::at, groups: 2, anchored: true, global: false, required: &[], search: r127::search }),
    ("=", "", RegExp { at: r128::at, groups: 0, anchored: false, global: false, required: &["="], search: r128::search }),
    ("\\*$", "", RegExp { at: r129::at, groups: 0, anchored: false, global: false, required: &["*"], search: r129::search }),
    (",", "g", RegExp { at: r130::at, groups: 0, anchored: false, global: true, required: &[","], search: r130::search }),
    ("^\\\\([a-z]+|.)$", "i", RegExp { at: r131::at, groups: 1, anchored: true, global: false, required: &[], search: r131::search }),
    ("^(\\d+),(\\d+)$", "", RegExp { at: r132::at, groups: 2, anchored: true, global: false, required: &[","], search: r132::search }),
    ("^(\\d+|0x[0-9A-F]+)$", "i", RegExp { at: r133::at, groups: 1, anchored: true, global: false, required: &[], search: r133::search }),
    ("[\\u{FDD0}-\\u{FDEF}\\u{FFFE}\\u{FFFF}\\u{1FFFE}\\u{1FFFF}\\u{2FFFE}\\u{2FFFF}\\u{3FFFE}\\u{3FFFF}\\u{4FFFE}\\u{4FFFF}\\u{5FFFE}\\u{5FFFF}\\u{6FFFE}\\u{6FFFF}\\u{7FFFE}\\u{7FFFF}\\u{8FFFE}\\u{8FFFF}\\u{9FFFE}\\u{9FFFF}\\u{AFFFE}\\u{AFFFF}\\u{BFFFE}\\u{BFFFF}\\u{CFFFE}\\u{CFFFF}\\u{DFFFE}\\u{DFFFF}\\u{EFFFE}\\u{EFFFF}\\u{FFFFE}\\u{FFFFF}\\u{10FFFE}\\u{10FFFF}]", "u", RegExp { at: r134::at, groups: 0, anchored: false, global: false, required: &[], search: r134::search }),
    ("[\\x00-\\x1f\\x7f-\\x9f \"'>/=]", "", RegExp { at: r135::at, groups: 0, anchored: false, global: false, required: &[], search: r135::search }),
    ("^[ctb]$", "", RegExp { at: r136::at, groups: 0, anchored: true, global: false, required: &[], search: r136::search }),
    ("\\\\delimsize", "g", RegExp { at: r137::at, groups: 0, anchored: false, global: true, required: &["\\delimsize"], search: r137::search }),
    ("^[-+]?(?:\\d+(?:\\.\\d*)?|\\.\\d+)$", "", RegExp { at: r138::at, groups: 0, anchored: true, global: false, required: &[], search: r138::search }),
    ("\\\\underset{\\\\lower2mu{(.*?)}}{\\\\overset{(.*?)}{\\\\long(.*?)}}", "g", RegExp { at: r139::at, groups: 3, anchored: false, global: true, required: &["\\underset{\\lower2mu{", "}}{\\overset{", "}{\\long", "}}"], search: r139::search }),
    ("\\\\overset{(.*?)}{\\\\long(.*?)}", "g", RegExp { at: r140::at, groups: 2, anchored: false, global: true, required: &["\\overset{", "}{\\long", "}"], search: r140::search }),
    ("\\\\rlap\\{\\\\lower\\.1em\\{-\\}\\}\\\\raise\\.1em\\{\\\\tripledash\\}", "g", RegExp { at: r141::at, groups: 0, anchored: false, global: true, required: &["\\rlap{\\lower.1em{-}}\\raise.1em{\\tripledash}"], search: r141::search }),
    ("\\\\rlap\\{\\\\lower\\.2em\\{-\\}\\}\\\\rlap\\{\\\\raise\\.2em\\{\\\\tripledash\\}\\}-", "g", RegExp { at: r142::at, groups: 0, anchored: false, global: true, required: &["\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{\\tripledash}}-"], search: r142::search }),
    ("\\\\rlap\\{\\\\lower\\.2em\\{-\\}\\}\\\\rlap\\{\\\\raise.2em\\{-\\}\\}\\\\tripledash", "g", RegExp { at: r143::at, groups: 0, anchored: false, global: true, required: &["\\rlap{\\lower.2em{-}}\\rlap{\\raise", "2em{-}}\\tripledash"], search: r143::search }),
    ("\\\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))", "g", RegExp { at: r144::at, groups: 1, anchored: false, global: true, required: &["\\"], search: r144::search }),
    ("^(.|[a-z]+)$", "i", RegExp { at: r145::at, groups: 1, anchored: true, global: false, required: &[], search: r145::search }),
    ("^[0-9]+$", "", RegExp { at: r146::at, groups: 0, anchored: true, global: false, required: &[], search: r146::search }),
    ("^[1-9]$", "", RegExp { at: r147::at, groups: 0, anchored: true, global: false, required: &[], search: r147::search }),
    ("^ +", "", RegExp { at: r148::at, groups: 0, anchored: true, global: false, required: &[], search: r148::search }),
    ("[a-z]+|.", "i", RegExp { at: r149::at, groups: 0, anchored: false, global: false, required: &[], search: r149::search }),
    ("\\\\[a-z]+$", "i", RegExp { at: r150::at, groups: 0, anchored: false, global: false, required: &[], search: r150::search }),
    ("[a-z]", "i", RegExp { at: r151::at, groups: 0, anchored: false, global: false, required: &[], search: r151::search }),
    ("\\n", "g", RegExp { at: r152::at, groups: 0, anchored: false, global: true, required: &["\n"], search: r152::search }),
    ("[^_a-zA-Z0-9]", "", RegExp { at: r153::at, groups: 0, anchored: false, global: false, required: &[], search: r153::search }),
    ("^\\/(.*)\\/([dgimsuvy]*)$", "", RegExp { at: r154::at, groups: 2, anchored: true, global: false, required: &["/", "/"], search: r154::search }),
    (" ", "g", RegExp { at: r155::at, groups: 0, anchored: false, global: true, required: &[" "], search: r155::search }),
    ("^(\\d+(\\.\\d*)?|\\.\\d+),(\\d+(\\.\\d*)?|\\.\\d+)$", "", RegExp { at: r156::at, groups: 4, anchored: true, global: false, required: &[","], search: r156::search }),
    ("^0x", "", RegExp { at: r157::at, groups: 0, anchored: true, global: false, required: &["0x"], search: r157::search }),
    ("^(x[0-9A-Fa-f]+|[0-9]+)$", "", RegExp { at: r158::at, groups: 1, anchored: true, global: false, required: &[], search: r158::search }),
    ("^[0-9A-F]{1,6}$", "", RegExp { at: r159::at, groups: 0, anchored: true, global: false, required: &[], search: r159::search }),
    ("^'([0-7]{1,7}) ?", "u", RegExp { at: r160::at, groups: 1, anchored: true, global: false, required: &["'"], search: r160::search }),
    ("^\"([0-9A-F]{1,6}) ?", "", RegExp { at: r161::at, groups: 1, anchored: true, global: false, required: &["\""], search: r161::search }),
    ("^`(?:(\\\\\\S)|(.))", "u", RegExp { at: r162::at, groups: 2, anchored: true, global: false, required: &["`"], search: r162::search }),
    ("^([0-9]{1,7}) ?", "", RegExp { at: r163::at, groups: 1, anchored: true, global: false, required: &[], search: r163::search }),
    ("^\\\\end\\s*\\{cases\\*\\}", "", RegExp { at: r164::at, groups: 0, anchored: true, global: false, required: &["\\end", "{cases*}"], search: r164::search }),
    ("^\\\\end\\s*\\{dcases\\*\\}", "", RegExp { at: r165::at, groups: 0, anchored: true, global: false, required: &["\\end", "{dcases*}"], search: r165::search }),
    ("^\\\\end\\s*\\{rcases\\*\\}", "", RegExp { at: r166::at, groups: 0, anchored: true, global: false, required: &["\\end", "{rcases*}"], search: r166::search }),
    ("^\\\\end\\s*\\{drcases\\*\\}", "", RegExp { at: r167::at, groups: 0, anchored: true, global: false, required: &["\\end", "{drcases*}"], search: r167::search }),
];

// /^$/
mod r0 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^./
mod r1 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s/
mod r2 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s(?=[A-Z\\$])/
mod r3 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z' | '\\' | '$') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s$/
mod r4 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[a-z]/
mod r5 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^x/
mod r6 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("x") && done(s, i + 1, st)
    }
}

// /^x$/
mod r7 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("x") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^i$/
mod r8 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("i") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[a-zA-Z\u03B1-\u03C9\u0391-\u03A9?@]|(?:\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\s+|\{\}|(?![a-zA-Z]))))+/
mod r9 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        let mut trail = Trail::new();
        let mut i = i;
        let mut run = 0usize;
        let mut pc = 82;
        loop {
            match pc {
                0 => {
                    st.caps[0] = Some((st.open[0], i));
                    if !out.is_empty() {
                        out[..1].copy_from_slice(&st.caps);
                    }
                    return true;
                }
                1 => {
                    if st.count[0] >= 1 {
                        trail.push(Back::Try(0, i));
                    }
                    pc = 3;
                    continue;
                }
                2 => {
                    if i != st.start[0] {
                        trail.push(Back::Count(0, st.count[0]));
                        st.count[0] += 1;
                        pc = 1;
                        continue;
                    }
                }
                3 => {
                    trail.push(Back::Start(0, st.start[0]));
                    st.start[0] = i;
                    pc = 80;
                    continue;
                }
                4 => {
                    if let Some(c) = s[i..].chars().next() {
                        if matches!(c, 'a'..='z' | 'A'..='Z' | 'α'..='ω' | 'Α'..='Ω' | '?' | '@') {
                            i += c.len_utf8();
                            pc = 2;
                            continue;
                        }
                    }
                }
                5 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if is_js_space(c) => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(2, j, n, 1));
                        }
                        i = j;
                        pc = 2;
                        continue;
                    }
                }
                6 => {
                    if s[i..].starts_with("{}") {
                        i += 2;
                        pc = 2;
                        continue;
                    }
                }
                7 => {
                    let saved = st.caps;
                    let found = f1(s, i, st);
                    if found != true {
                        pc = 2;
                        continue;
                    }
                    st.caps = saved;
                }
                8 => {
                    trail.push(Back::Try(7, i));
                    pc = 6;
                    continue;
                }
                9 => {
                    trail.push(Back::Try(8, i));
                    pc = 5;
                    continue;
                }
                10 => {
                    if s[i..].starts_with("alpha") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                11 => {
                    if s[i..].starts_with("beta") {
                        i += 4;
                        pc = 9;
                        continue;
                    }
                }
                12 => {
                    if s[i..].starts_with("gamma") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                13 => {
                    if s[i..].starts_with("delta") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                14 => {
                    if s[i..].starts_with("epsilon") {
                        i += 7;
                        pc = 9;
                        continue;
                    }
                }
                15 => {
                    if s[i..].starts_with("zeta") {
                        i += 4;
                        pc = 9;
                        continue;
                    }
                }
                16 => {
                    if s[i..].starts_with("eta") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                17 => {
                    if s[i..].starts_with("theta") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                18 => {
                    if s[i..].starts_with("iota") {
                        i += 4;
                        pc = 9;
                        continue;
                    }
                }
                19 => {
                    if s[i..].starts_with("kappa") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                20 => {
                    if s[i..].starts_with("lambda") {
                        i += 6;
                        pc = 9;
                        continue;
                    }
                }
                21 => {
                    if s[i..].starts_with("mu") {
                        i += 2;
                        pc = 9;
                        continue;
                    }
                }
                22 => {
                    if s[i..].starts_with("nu") {
                        i += 2;
                        pc = 9;
                        continue;
                    }
                }
                23 => {
                    if s[i..].starts_with("xi") {
                        i += 2;
                        pc = 9;
                        continue;
                    }
                }
                24 => {
                    if s[i..].starts_with("omicron") {
                        i += 7;
                        pc = 9;
                        continue;
                    }
                }
                25 => {
                    if s[i..].starts_with("pi") {
                        i += 2;
                        pc = 9;
                        continue;
                    }
                }
                26 => {
                    if s[i..].starts_with("rho") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                27 => {
                    if s[i..].starts_with("sigma") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                28 => {
                    if s[i..].starts_with("tau") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                29 => {
                    if s[i..].starts_with("upsilon") {
                        i += 7;
                        pc = 9;
                        continue;
                    }
                }
                30 => {
                    if s[i..].starts_with("phi") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                31 => {
                    if s[i..].starts_with("chi") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                32 => {
                    if s[i..].starts_with("psi") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                33 => {
                    if s[i..].starts_with("omega") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                34 => {
                    if s[i..].starts_with("Gamma") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                35 => {
                    if s[i..].starts_with("Delta") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                36 => {
                    if s[i..].starts_with("Theta") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                37 => {
                    if s[i..].starts_with("Lambda") {
                        i += 6;
                        pc = 9;
                        continue;
                    }
                }
                38 => {
                    if s[i..].starts_with("Xi") {
                        i += 2;
                        pc = 9;
                        continue;
                    }
                }
                39 => {
                    if s[i..].starts_with("Pi") {
                        i += 2;
                        pc = 9;
                        continue;
                    }
                }
                40 => {
                    if s[i..].starts_with("Sigma") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                41 => {
                    if s[i..].starts_with("Upsilon") {
                        i += 7;
                        pc = 9;
                        continue;
                    }
                }
                42 => {
                    if s[i..].starts_with("Phi") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                43 => {
                    if s[i..].starts_with("Psi") {
                        i += 3;
                        pc = 9;
                        continue;
                    }
                }
                44 => {
                    if s[i..].starts_with("Omega") {
                        i += 5;
                        pc = 9;
                        continue;
                    }
                }
                45 => {
                    trail.push(Back::Try(44, i));
                    pc = 43;
                    continue;
                }
                46 => {
                    trail.push(Back::Try(45, i));
                    pc = 42;
                    continue;
                }
                47 => {
                    trail.push(Back::Try(46, i));
                    pc = 41;
                    continue;
                }
                48 => {
                    trail.push(Back::Try(47, i));
                    pc = 40;
                    continue;
                }
                49 => {
                    trail.push(Back::Try(48, i));
                    pc = 39;
                    continue;
                }
                50 => {
                    trail.push(Back::Try(49, i));
                    pc = 38;
                    continue;
                }
                51 => {
                    trail.push(Back::Try(50, i));
                    pc = 37;
                    continue;
                }
                52 => {
                    trail.push(Back::Try(51, i));
                    pc = 36;
                    continue;
                }
                53 => {
                    trail.push(Back::Try(52, i));
                    pc = 35;
                    continue;
                }
                54 => {
                    trail.push(Back::Try(53, i));
                    pc = 34;
                    continue;
                }
                55 => {
                    trail.push(Back::Try(54, i));
                    pc = 33;
                    continue;
                }
                56 => {
                    trail.push(Back::Try(55, i));
                    pc = 32;
                    continue;
                }
                57 => {
                    trail.push(Back::Try(56, i));
                    pc = 31;
                    continue;
                }
                58 => {
                    trail.push(Back::Try(57, i));
                    pc = 30;
                    continue;
                }
                59 => {
                    trail.push(Back::Try(58, i));
                    pc = 29;
                    continue;
                }
                60 => {
                    trail.push(Back::Try(59, i));
                    pc = 28;
                    continue;
                }
                61 => {
                    trail.push(Back::Try(60, i));
                    pc = 27;
                    continue;
                }
                62 => {
                    trail.push(Back::Try(61, i));
                    pc = 26;
                    continue;
                }
                63 => {
                    trail.push(Back::Try(62, i));
                    pc = 25;
                    continue;
                }
                64 => {
                    trail.push(Back::Try(63, i));
                    pc = 24;
                    continue;
                }
                65 => {
                    trail.push(Back::Try(64, i));
                    pc = 23;
                    continue;
                }
                66 => {
                    trail.push(Back::Try(65, i));
                    pc = 22;
                    continue;
                }
                67 => {
                    trail.push(Back::Try(66, i));
                    pc = 21;
                    continue;
                }
                68 => {
                    trail.push(Back::Try(67, i));
                    pc = 20;
                    continue;
                }
                69 => {
                    trail.push(Back::Try(68, i));
                    pc = 19;
                    continue;
                }
                70 => {
                    trail.push(Back::Try(69, i));
                    pc = 18;
                    continue;
                }
                71 => {
                    trail.push(Back::Try(70, i));
                    pc = 17;
                    continue;
                }
                72 => {
                    trail.push(Back::Try(71, i));
                    pc = 16;
                    continue;
                }
                73 => {
                    trail.push(Back::Try(72, i));
                    pc = 15;
                    continue;
                }
                74 => {
                    trail.push(Back::Try(73, i));
                    pc = 14;
                    continue;
                }
                75 => {
                    trail.push(Back::Try(74, i));
                    pc = 13;
                    continue;
                }
                76 => {
                    trail.push(Back::Try(75, i));
                    pc = 12;
                    continue;
                }
                77 => {
                    trail.push(Back::Try(76, i));
                    pc = 11;
                    continue;
                }
                78 => {
                    trail.push(Back::Try(77, i));
                    pc = 10;
                    continue;
                }
                79 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '\\' {
                            i += c.len_utf8();
                            pc = 78;
                            continue;
                        }
                    }
                }
                80 => {
                    trail.push(Back::Try(79, i));
                    pc = 4;
                    continue;
                }
                81 => {
                    trail.push(Back::Count(0, st.count[0]));
                    st.count[0] = 0;
                    pc = 1;
                    continue;
                }
                82 => {
                    if i == 0 {
                        pc = 81;
                        continue;
                    }
                }
                _ => unreachable!(),
            }
            match back(s, &mut trail, st, &mut i, &mut run) {
                Some(p) => pc = p,
                None => return false,
            }
        }
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\s+|\{\}|(?![a-zA-Z]))/
mod r10 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f43(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f43(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f42(s, i, st)
    }

    fn f42(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f41(s, i + 1, st)
    }

    fn f41(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st) || f10(s, i, st) || f11(s, i, st) || f12(s, i, st) || f13(s, i, st) || f14(s, i, st) || f15(s, i, st) || f16(s, i, st) || f17(s, i, st) || f18(s, i, st) || f19(s, i, st) || f20(s, i, st) || f21(s, i, st) || f22(s, i, st) || f23(s, i, st) || f24(s, i, st) || f25(s, i, st) || f26(s, i, st) || f27(s, i, st) || f28(s, i, st) || f29(s, i, st) || f30(s, i, st) || f31(s, i, st) || f32(s, i, st) || f33(s, i, st) || f34(s, i, st) || f35(s, i, st) || f36(s, i, st) || f37(s, i, st) || f38(s, i, st) || f39(s, i, st) || f40(s, i, st)
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Omega") && f5(s, i + 5, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Psi") && f5(s, i + 3, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Phi") && f5(s, i + 3, st)
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Upsilon") && f5(s, i + 7, st)
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Sigma") && f5(s, i + 5, st)
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Pi") && f5(s, i + 2, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Xi") && f5(s, i + 2, st)
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Lambda") && f5(s, i + 6, st)
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Theta") && f5(s, i + 5, st)
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Delta") && f5(s, i + 5, st)
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Gamma") && f5(s, i + 5, st)
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omega") && f5(s, i + 5, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("psi") && f5(s, i + 3, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("chi") && f5(s, i + 3, st)
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("phi") && f5(s, i + 3, st)
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("upsilon") && f5(s, i + 7, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("tau") && f5(s, i + 3, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sigma") && f5(s, i + 5, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("rho") && f5(s, i + 3, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pi") && f5(s, i + 2, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omicron") && f5(s, i + 7, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("xi") && f5(s, i + 2, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("nu") && f5(s, i + 2, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("mu") && f5(s, i + 2, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("lambda") && f5(s, i + 6, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("kappa") && f5(s, i + 5, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iota") && f5(s, i + 4, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("theta") && f5(s, i + 5, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eta") && f5(s, i + 3, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("zeta") && f5(s, i + 4, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("epsilon") && f5(s, i + 7, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("delta") && f5(s, i + 5, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("gamma") && f5(s, i + 5, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("beta") && f5(s, i + 4, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("alpha") && f5(s, i + 5, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f3(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && done(s, i + 2, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:([a-z])(?:$|[^a-zA-Z]))$/
mod r11 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f6(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f4(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^\$(?:([a-z])(?:$|[^a-zA-Z]))\$$/
mod r12 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:\$?[\u03B1-\u03C9]\$?|\$?\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega)\s*\$?)(?:\s+|\{\}|(?![a-zA-Z]))$/
mod r13 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f40(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f39(s, i, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        f9(s, i, st) || f38(s, i, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f37(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f36(s, i + 1, st)
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        f12(s, i, st) || f13(s, i, st) || f14(s, i, st) || f15(s, i, st) || f16(s, i, st) || f17(s, i, st) || f18(s, i, st) || f19(s, i, st) || f20(s, i, st) || f21(s, i, st) || f22(s, i, st) || f23(s, i, st) || f24(s, i, st) || f25(s, i, st) || f26(s, i, st) || f27(s, i, st) || f28(s, i, st) || f29(s, i, st) || f30(s, i, st) || f31(s, i, st) || f32(s, i, st) || f33(s, i, st) || f34(s, i, st) || f35(s, i, st)
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omega") && f11(s, i + 5, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("psi") && f11(s, i + 3, st)
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("chi") && f11(s, i + 3, st)
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("phi") && f11(s, i + 3, st)
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("upsilon") && f11(s, i + 7, st)
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("tau") && f11(s, i + 3, st)
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sigma") && f11(s, i + 5, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("rho") && f11(s, i + 3, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pi") && f11(s, i + 2, st)
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omicron") && f11(s, i + 7, st)
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("xi") && f11(s, i + 2, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("nu") && f11(s, i + 2, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("mu") && f11(s, i + 2, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("lambda") && f11(s, i + 6, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("kappa") && f11(s, i + 5, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iota") && f11(s, i + 4, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("theta") && f11(s, i + 5, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eta") && f11(s, i + 3, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("zeta") && f11(s, i + 4, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("epsilon") && f11(s, i + 7, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("delta") && f11(s, i + 5, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("gamma") && f11(s, i + 5, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("beta") && f11(s, i + 4, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("alpha") && f11(s, i + 5, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'α'..='ω') => f7(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f2(s, i, st) || f3(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f4(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        f1(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && f1(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[0-9]+/
mod r14 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^[+\-]?(?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))/
mod r15 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f12(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f5(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^[+\-]?[0-9]+(?:[.,][0-9]+)?/
mod r16 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f5(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.' | ',') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+)?)\^([+\-]?[0-9]+|\{[+\-]?[0-9]+\})/
mod r17 {
    use super::*;

    type S = St<4, 3>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f35(s, i, st) {
            if !out.is_empty() {
                out[..4].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f24(s, i, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[2], st.start[2]);
        st.count[2] = 0;
        let found = f25(s, i, st);
        (st.count[2], st.start[2]) = saved;
        found
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        st.count[2] < 1 && {
            let saved = st.start[2];
            st.start[2] = i;
            let found = f34(s, i, st);
            st.start[2] = saved;
            found
        } || f23(s, i, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f28(s, i, st) || f29(s, i, st) || f30(s, i, st) || f31(s, i, st) || f33(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f32(s, i + 3, st)
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f27(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f27(s, i + 1, st)
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f27(s, i + 1, st)
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f27(s, i + 3, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f27(s, i + 2, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f26(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[2] {
            return false;
        }
        let count = st.count[2];
        st.count[2] = count + 1;
        let found = f25(s, i, st);
        st.count[2] = count;
        found
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f16(s, i, st) || f22(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f17(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f18(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        st.count[1] < 1 && {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f21(s, i, st);
            st.start[1] = saved;
            found
        } || f10(s, i, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f20(s, i + 1, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f19(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f18(s, i, st);
        st.count[1] = count;
        found
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f12(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f15(s, i, st);
            st.start[0] = saved;
            found
        } || f10(s, i, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f14(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f13(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f12(s, i, st);
        st.count[0] = count;
        found
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f9(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f3(s, i, st) || f7(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && f6(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f5(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && f1(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }
}

// /^_\{(\([a-z]{1,3}\))\}/
mod r18 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_{") && f6(s, i + 2, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f5(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 3 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && done(s, i + 1, st)
    }
}

// /^(?:\\\{|\[|\()/
mod r19 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && done(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("[") && done(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\{") && done(s, i + 2, st)
    }
}

// /^(?:\)|\]|\\\})/
mod r20 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\}") && done(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("]") && done(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && done(s, i + 1, st)
    }
}

// /^[,;]\s*/
mod r21 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | ';') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^[,;]/
mod r22 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | ';') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^[.]/
mod r23 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^([.\u22C5\u00B7\u2022]|[*])\s*/
mod r24 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '*') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.' | '⋅' | '·' | '•') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\.\.\.(?=$|[^.])/
mod r25 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("...") && f3(s, i + 3, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '.')) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^\^([0-9]+|[^\\_])/
mod r26 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f2(s, i, st) || f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '\\' | '_')) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^\^(\\[a-zA-Z]+)\s*/
mod r27 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\^(-?\d+)/
mod r28 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '-' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^'/
mod r29 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("'") && done(s, i + 1, st)
    }
}

// /^_([+\-]?[0-9]+|[^\\])/
mod r30 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '\\')) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^_(\\[a-zA-Z]+)\s*/
mod r31 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:\^(?=_)|\_(?=\^)|[\^_]$)/
mod r32 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f6(s, i, st) || f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '^' | '_') => f7(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f4(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && yes(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && yes(s, i + 1, st)
    }
}

// /^\{\}(?=\^)/
mod r33 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && f2(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && yes(s, i + 1, st)
    }
}

// /^\{\}/
mod r34 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && done(s, i + 2, st)
    }
}

// /^[=<>]/
mod r35 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '=' | '<' | '>') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^[#\u2261]/
mod r36 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '#' | '≡') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\+/
mod r37 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && done(s, i + 1, st)
    }
}

// /^-(?=[\s_},;\]/]|$|\([a-z]+\))/
mod r38 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f6(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st) || f5(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && yes(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, '_' | '}' | ',' | ';' | ']' | '/') || is_js_space(c)) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^-(?=[0-9])/
mod r39 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '0'..='9') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^-(?=(?:[spd]|sp)(?:$|[\s,;\)\]\}]))/
mod r40 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f6(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sp") && f3(s, i + 2, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 's' | 'p' | 'd') => f3(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, ',' | ';' | ')' | ']' | '}') || is_js_space(c)) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^-/
mod r41 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && done(s, i + 1, st)
    }
}

// /^(?:\\pm|\$\\pm\$|\+-|\+\/-)/
mod r42 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st) || f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && done(s, i + 3, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && done(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\pm$") && done(s, i + 5, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && done(s, i + 3, st)
    }
}

// /^(?:\+|(?:[\-=<>]|<<|>>|\\approx|\$\\approx\$)(?=\s|$|-?[0-9]))/
mod r43 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f14(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f13(s, i, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f12(s, i, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        f7(s, i, st) || f8(s, i, st) || f9(s, i, st) || f10(s, i, st) || f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\approx$") && f6(s, i + 9, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\approx") && f6(s, i + 7, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(">>") && f6(s, i + 2, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<<") && f6(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '-' | '=' | '<' | '>') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f2(s, i, st) || f3(s, i, st) || f5(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '-' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '0'..='9') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && done(s, i + 1, st)
    }
}

// /^(?:v|\(v\)|\^|\(\^\))(?=$|[\s,;\)\]\}])/
mod r44 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st) || f6(s, i, st) || f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(^)") && f3(s, i + 3, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f3(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(v)") && f3(s, i + 3, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("v") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, ',' | ';' | ')' | ']' | '}') || is_js_space(c)) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^(?:<->|<-->|->|<-|<=>>|<<=>|<=>|[\u2192\u27F6\u21CC])/
mod r45 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st) || f4(s, i, st) || f5(s, i, st) || f6(s, i, st) || f7(s, i, st) || f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '→' | '⟶' | '⇌') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<=>") && done(s, i + 3, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<<=>") && done(s, i + 4, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<=>>") && done(s, i + 4, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<-") && done(s, i + 2, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("->") && done(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<-->") && done(s, i + 4, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<->") && done(s, i + 3, st)
    }
}

// /^[CMT](?=\[)/
mod r46 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'C' | 'M' | 'T') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("[") && yes(s, i + 1, st)
    }
}

// /^(&|\\\\|\\hline)\s*/
mod r47 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st) || f5(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\hline") && f2(s, i + 6, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\\\") && f2(s, i + 2, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("&") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:\\[,\ ;:])/
mod r48 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | ' ' | ';' | ':') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\\ca(?:\s+|(?![a-zA-Z]))/
mod r49 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\ca") && f4(s, i + 3, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f2(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:\\[a-zA-Z]+\s*|\\[_&{}%])/
mod r50 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '_' | '&' | '{' | '}' | '%') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:[0-9]{1,2}[spdfgh]|[0-9]{0,2}sp)(?=$|[^a-zA-Z])/
mod r51 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        f5(s, i, st) || f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 2 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sp") && f3(s, i + 2, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 2 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 's' | 'p' | 'd' | 'f' | 'g' | 'h') => f3(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^[\/~|]/
mod r52 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '/' | '~' | '|') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^(?:[+-][IVX]+|(?:\\pm|\$\\pm\$|\+-|\+\/-)\s*0)$/
mod r53 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f12(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f5(s, i + 3, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f5(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\pm$") && f5(s, i + 5, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f5(s, i + 3, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("0") && f1(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'I' | 'V' | 'X') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[+-]?[IVX]+|(?:\\pm|\$\\pm\$|\+-|\+\/-)\s*0)$/
mod r54 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f12(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f5(s, i + 3, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f5(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\pm$") && f5(s, i + 5, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f5(s, i + 3, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("0") && f1(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'I' | 'V' | 'X') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+(?:\$[a-z]\$|[a-z])?$/
mod r55 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f19(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f18(s, i, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f17(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        f12(s, i, st) || f15(s, i, st) || f16(s, i, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f11(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f14(s, i + 1, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f13(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f11(s, i + 1, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f10(s, i + 1, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f3(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f9(s, i, st);
            st.start[0] = saved;
            found
        } || f1(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        f7(s, i, st) || f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f6(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f3(s, i, st);
        st.count[0] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[A-Z][a-z]{0,2}|i)(?=,)/
mod r56 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("i") && f2(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z') => f3(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 2 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(",") && yes(s, i + 1, st)
    }
}

// /^(?:pH|pOH|pC|pK|iPr|iBu)(?=$|[^a-zA-Z])/
mod r57 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f11(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st) || f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iBu") && f3(s, i + 3, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iPr") && f3(s, i + 3, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pK") && f3(s, i + 2, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pC") && f3(s, i + 2, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pOH") && f3(s, i + 3, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pH") && f3(s, i + 2, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^\s*(\/)\s*/
mod r58 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\s*(\/\/)\s*/
mod r59 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("//") && f2(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\s*[*.]\s*/
mod r60 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '*' | '.') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\\[a-zA-Z]+\{/
mod r61 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && done(s, i + 1, st)
    }
}

// /^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))?(\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))\))?(?:(?:([eE])|\s*(\*|x|\\times|\u00D7)\s*10\^)([+\-]?[0-9]+|\{[+\-]?[0-9]+\}))?/
mod r62 {
    use super::*;

    type S = St<7, 6>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f67(s, i, st) {
            if !out.is_empty() {
                out[..7].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f67(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f56(s, i, st)
    }

    fn f56(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[5], st.start[5]);
        st.count[5] = 0;
        let found = f57(s, i, st);
        (st.count[5], st.start[5]) = saved;
        found
    }

    fn f57(s: &str, i: usize, st: &mut S) -> bool {
        st.count[5] < 1 && {
            let saved = st.start[5];
            st.start[5] = i;
            let found = f66(s, i, st);
            st.start[5] = saved;
            found
        } || f42(s, i, st)
    }

    fn f66(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f60(s, i, st) || f61(s, i, st) || f62(s, i, st) || f63(s, i, st) || f65(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f65(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f64(s, i + 3, st)
    }

    fn f64(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f59(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f63(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f59(s, i + 1, st)
    }

    fn f62(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f59(s, i + 1, st)
    }

    fn f61(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f59(s, i + 3, st)
    }

    fn f60(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f59(s, i + 2, st)
    }

    fn f59(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f58(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f58(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[5] {
            return false;
        }
        let count = st.count[5];
        st.count[5] = count + 1;
        let found = f57(s, i, st);
        st.count[5] = count;
        found
    }

    fn f42(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[3], st.start[3]);
        st.count[3] = 0;
        let found = f43(s, i, st);
        (st.count[3], st.start[3]) = saved;
        found
    }

    fn f43(s: &str, i: usize, st: &mut S) -> bool {
        st.count[3] < 1 && {
            let saved = st.start[3];
            st.start[3] = i;
            let found = f55(s, i, st);
            st.start[3] = saved;
            found
        } || f25(s, i, st)
    }

    fn f55(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f51(s, i, st) || f54(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f54(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f53(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f53(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f52(s, i + 1, st)
    }

    fn f52(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f45(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f51(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f46(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f46(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[4], st.start[4]);
        st.count[4] = 0;
        let found = f47(s, i, st);
        (st.count[4], st.start[4]) = saved;
        found
    }

    fn f47(s: &str, i: usize, st: &mut S) -> bool {
        st.count[4] < 1 && {
            let saved = st.start[4];
            st.start[4] = i;
            let found = f50(s, i, st);
            st.start[4] = saved;
            found
        } || f45(s, i, st)
    }

    fn f50(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f49(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f49(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f48(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f48(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[4] {
            return false;
        }
        let count = st.count[4];
        st.count[4] = count + 1;
        let found = f47(s, i, st);
        st.count[4] = count;
        found
    }

    fn f45(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f44(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f44(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[3] {
            return false;
        }
        let count = st.count[3];
        st.count[3] = count + 1;
        let found = f43(s, i, st);
        st.count[3] = count;
        found
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f26(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        st.count[1] < 1 && {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f41(s, i, st);
            st.start[1] = saved;
            found
        } || f1(s, i, st)
    }

    fn f41(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f40(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f39(s, i + 1, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        f35(s, i, st) || f38(s, i, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f37(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f36(s, i + 1, st)
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f29(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f30(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[2], st.start[2]);
        st.count[2] = 0;
        let found = f31(s, i, st);
        (st.count[2], st.start[2]) = saved;
        found
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        st.count[2] < 1 && {
            let saved = st.start[2];
            st.start[2] = i;
            let found = f34(s, i, st);
            st.start[2] = saved;
            found
        } || f29(s, i, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f33(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f32(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[2] {
            return false;
        }
        let count = st.count[2];
        st.count[2] = count + 1;
        let found = f31(s, i, st);
        st.count[2] = count;
        found
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f28(s, i + 1, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f27(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f26(s, i, st);
        st.count[1] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f24(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        f14(s, i, st) || f23(s, i, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f22(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[5];
        st.open[5] = i;
        let found = f18(s, i, st) || f19(s, i, st) || f20(s, i, st) || f21(s, i, st);
        st.open[5] = saved;
        found
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("×") && f17(s, i + 2, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\times") && f17(s, i + 6, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("x") && f17(s, i + 1, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("*") && f17(s, i + 1, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[5];
        st.caps[5] = Some((st.open[5], i));
        if f16(s, i, st) {
            return true;
        }
        st.caps[5] = before;
        false
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("10^") && f11(s, i + 3, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[4];
        st.open[4] = i;
        let found = f13(s, i, st);
        st.open[4] = saved;
        found
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'e' | 'E') => f12(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[4];
        st.caps[4] = Some((st.open[4], i));
        if f11(s, i, st) {
            return true;
        }
        st.caps[4] = before;
        false
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[6];
        st.open[6] = i;
        let found = f6(s, i, st) || f10(s, i, st);
        st.open[6] = saved;
        found
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && f9(s, i + 1, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f7(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && f4(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f5(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[6];
        st.caps[6] = Some((st.open[6], i));
        if f3(s, i, st) {
            return true;
        }
        st.caps[6] = before;
        false
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^\([a-z]{1,3}(?=[\),])/
mod r63 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 3 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ')' | ',') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^($|[\s,;\)\]\}])/
mod r64 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f2(s, i, st) || f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, ',' | ';' | ')' | ']' | '}') || is_js_space(c)) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^(?:\((?:\\ca\s?)?\$[amothc]\$\))/
mod r65 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f5(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f8(s, i, st);
            st.start[0] = saved;
            found
        } || f3(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\ca") && f7(s, i + 3, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f5(s, i, st);
        st.count[0] = count;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a' | 'm' | 'o' | 't' | 'h' | 'c') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$)") && done(s, i + 2, st)
    }
}

// /^(?=\{)/
mod r66 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && yes(s, i + 1, st)
    }
}

// /^(?:(?:(?:\([+\-]?[0-9]+\/[0-9]+\)|[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+|[+\-]?[0-9]+[.,][0-9]+|[+\-]?\.[0-9]+|[+\-]?[0-9]+)(?:[a-z](?=\s*[A-Z]))?)|[+\-]?[a-z](?=\s*[A-Z])|\+(?!\s))/
mod r67 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f42(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f42(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f41(s, i, st)
    }

    fn f41(s: &str, i: usize, st: &mut S) -> bool {
        f32(s, i, st) || f37(s, i, st) || f40(s, i, st)
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f39(s, i + 1, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f38(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f36(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f35(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f34(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f33(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        f13(s, i, st) || f22(s, i, st) || f26(s, i, st) || f29(s, i, st) || f31(s, i, st)
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f30(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f28(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f27(s, i + 1, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f25(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f24(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.' | ',') => f23(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f21(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        f16(s, i, st) || f19(s, i, st) || f20(s, i, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f15(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f18(s, i + 1, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f17(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f15(s, i + 1, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f14(s, i + 1, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f12(s, i + 1, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f9(s, i + 1, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f7(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f5(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        f3(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^\$(?:\(?[+\-]?(?:[0-9]*[a-z]?[+\-])?[0-9]*[a-z](?:[+\-][0-9]*[a-z]?)?\)?|\+|-)\$$/
mod r68 {
    use super::*;

    type S = St<1, 2>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f24(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f23(s, i, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f22(s, i + 1, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        f19(s, i, st) || f20(s, i, st) || f21(s, i, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f2(s, i + 1, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f2(s, i + 1, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '(' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f18(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f12(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f13(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        st.count[1] < 1 && {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f17(s, i, st);
            st.start[1] = saved;
            found
        } || f11(s, i, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f16(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => f14(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f13(s, i, st);
        st.count[1] = count;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f5(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f9(s, i, st);
            st.start[0] = saved;
            found
        } || f3(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => f8(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f7(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f5(s, i, st);
        st.count[0] = count;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == ')' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^\([a-z]+\)$/
mod r69 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[a-z]|(?:[0-9\ \+\-\,\.\(\)]+[a-z])+[0-9\ \+\-\,\.\(\)]*|(?:[a-z][0-9\ \+\-\,\.\(\)]+)+[a-z]?)$/
mod r70 {
    use super::*;

    type S = St<1, 2>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        let mut trail = Trail::new();
        let mut i = i;
        let mut run = 0usize;
        let mut pc = 19;
        loop {
            match pc {
                0 => {
                    st.caps[0] = Some((st.open[0], i));
                    if !out.is_empty() {
                        out[..1].copy_from_slice(&st.caps);
                    }
                    return true;
                }
                1 => {
                    if i == s.len() {
                        pc = 0;
                        continue;
                    }
                }
                2 => {
                    if let Some(c) = s[i..].chars().next() {
                        if matches!(c, 'a'..='z') {
                            i += c.len_utf8();
                            pc = 1;
                            continue;
                        }
                    }
                }
                3 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, '0'..='9' | ' ' | '+' | '-' | ',' | '.' | '(' | ')') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n > 0 {
                        trail.push(Back::Fewer(1, j, n, 0));
                    }
                    i = j;
                    pc = 1;
                    continue;
                }
                4 => {
                    if st.count[0] >= 1 {
                        trail.push(Back::Try(3, i));
                    }
                    pc = 6;
                    continue;
                }
                5 => {
                    if i != st.start[0] {
                        trail.push(Back::Count(0, st.count[0]));
                        st.count[0] += 1;
                        pc = 4;
                        continue;
                    }
                }
                6 => {
                    trail.push(Back::Start(0, st.start[0]));
                    st.start[0] = i;
                    pc = 8;
                    continue;
                }
                7 => {
                    if let Some(c) = s[i..].chars().next() {
                        if matches!(c, 'a'..='z') {
                            i += c.len_utf8();
                            pc = 5;
                            continue;
                        }
                    }
                }
                8 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, '0'..='9' | ' ' | '+' | '-' | ',' | '.' | '(' | ')') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(7, j, n, 1));
                        }
                        i = j;
                        pc = 7;
                        continue;
                    }
                }
                9 => {
                    trail.push(Back::Count(0, st.count[0]));
                    st.count[0] = 0;
                    pc = 4;
                    continue;
                }
                10 => {
                    let mut j = i;
                    let mut n = 0usize;
                    while n < 1 {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, 'a'..='z') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n > 0 {
                        trail.push(Back::Fewer(1, j, n, 0));
                    }
                    i = j;
                    pc = 1;
                    continue;
                }
                11 => {
                    if st.count[1] >= 1 {
                        trail.push(Back::Try(10, i));
                    }
                    pc = 13;
                    continue;
                }
                12 => {
                    if i != st.start[1] {
                        trail.push(Back::Count(1, st.count[1]));
                        st.count[1] += 1;
                        pc = 11;
                        continue;
                    }
                }
                13 => {
                    trail.push(Back::Start(1, st.start[1]));
                    st.start[1] = i;
                    pc = 15;
                    continue;
                }
                14 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, '0'..='9' | ' ' | '+' | '-' | ',' | '.' | '(' | ')') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(12, j, n, 1));
                        }
                        i = j;
                        pc = 12;
                        continue;
                    }
                }
                15 => {
                    if let Some(c) = s[i..].chars().next() {
                        if matches!(c, 'a'..='z') {
                            i += c.len_utf8();
                            pc = 14;
                            continue;
                        }
                    }
                }
                16 => {
                    trail.push(Back::Count(1, st.count[1]));
                    st.count[1] = 0;
                    pc = 11;
                    continue;
                }
                17 => {
                    trail.push(Back::Try(16, i));
                    pc = 9;
                    continue;
                }
                18 => {
                    trail.push(Back::Try(17, i));
                    pc = 2;
                    continue;
                }
                19 => {
                    if i == 0 {
                        pc = 18;
                        continue;
                    }
                }
                _ => unreachable!(),
            }
            match back(s, &mut trail, st, &mut i, &mut run) {
                Some(p) => pc = p,
                None => return false,
            }
        }
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }
}

// /^[+\-]/
mod r71 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^([0-9]+|\$[a-z]\$|[a-z])\/([0-9]+)(\$[a-z]\$|[a-z])?$/
mod r72 {
    use super::*;

    type S = St<4, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f22(s, i, st) {
            if !out.is_empty() {
                out[..4].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f21(s, i, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f16(s, i, st) || f19(s, i, st) || f20(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f15(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f18(s, i + 1, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f17(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f15(s, i + 1, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f14(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f13(s, i + 1, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f12(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f2(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f3(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f10(s, i, st);
            st.start[0] = saved;
            found
        } || f1(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f8(s, i, st) || f9(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f4(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f3(s, i, st);
        st.count[0] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[1-9][0-9]*$/
mod r73 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '1'..='9') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /[,.]/
mod r74 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, ',' | '.'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /\u00B0C|\^oC|\^{o}C/g
mod r75 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) || f2(s, i, st) || f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^{o}C") && done(s, i + 5, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^oC") && done(s, i + 3, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("°C") && done(s, i + 3, st)
    }
}

// /\u00B0F|\^oF|\^{o}F/g
mod r76 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) || f2(s, i, st) || f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^{o}F") && done(s, i + 5, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^oF") && done(s, i + 3, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("°F") && done(s, i + 3, st)
    }
}

// /[\^_]/
mod r77 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '^' | '_'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '^' | '_') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s+/
mod r78 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /([^\\\s]|^)((?:\\\\)*(?:\\\s)?)?\s+$/
mod r79 {
    use super::*;

    type S = St<3, 3>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        let mut trail = Trail::new();
        let mut i = i;
        let mut run = 0usize;
        let mut pc = 24;
        loop {
            match pc {
                0 => {
                    st.caps[0] = Some((st.open[0], i));
                    if !out.is_empty() {
                        out[..3].copy_from_slice(&st.caps);
                    }
                    return true;
                }
                1 => {
                    if i == s.len() {
                        pc = 0;
                        continue;
                    }
                }
                2 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if is_js_space(c) => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(1, j, n, 1));
                        }
                        i = j;
                        pc = 1;
                        continue;
                    }
                }
                3 => {
                    if st.count[0] < 1 {
                        trail.push(Back::Try(2, i));
                        pc = 5;
                        continue;
                    }
                    pc = 2;
                    continue;
                }
                4 => {
                    if i != st.start[0] {
                        trail.push(Back::Count(0, st.count[0]));
                        st.count[0] += 1;
                        pc = 3;
                        continue;
                    }
                }
                5 => {
                    trail.push(Back::Start(0, st.start[0]));
                    st.start[0] = i;
                    pc = 18;
                    continue;
                }
                6 => {
                    trail.push(Back::Cap(2, st.caps[2]));
                    st.caps[2] = Some((st.open[2], i));
                    pc = 4;
                    continue;
                }
                7 => {
                    if st.count[1] < 1 {
                        trail.push(Back::Try(6, i));
                        pc = 9;
                        continue;
                    }
                    pc = 6;
                    continue;
                }
                8 => {
                    if i != st.start[1] {
                        trail.push(Back::Count(1, st.count[1]));
                        st.count[1] += 1;
                        pc = 7;
                        continue;
                    }
                }
                9 => {
                    trail.push(Back::Start(1, st.start[1]));
                    st.start[1] = i;
                    pc = 11;
                    continue;
                }
                10 => {
                    if let Some(c) = s[i..].chars().next() {
                        if is_js_space(c) {
                            i += c.len_utf8();
                            pc = 8;
                            continue;
                        }
                    }
                }
                11 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '\\' {
                            i += c.len_utf8();
                            pc = 10;
                            continue;
                        }
                    }
                }
                12 => {
                    trail.push(Back::Count(1, st.count[1]));
                    st.count[1] = 0;
                    pc = 7;
                    continue;
                }
                13 => {
                    trail.push(Back::Try(12, i));
                    pc = 15;
                    continue;
                }
                14 => {
                    if i != st.start[2] {
                        trail.push(Back::Count(2, st.count[2]));
                        st.count[2] += 1;
                        pc = 13;
                        continue;
                    }
                }
                15 => {
                    trail.push(Back::Start(2, st.start[2]));
                    st.start[2] = i;
                    pc = 16;
                    continue;
                }
                16 => {
                    if s[i..].starts_with("\\\\") {
                        i += 2;
                        pc = 14;
                        continue;
                    }
                }
                17 => {
                    trail.push(Back::Count(2, st.count[2]));
                    st.count[2] = 0;
                    pc = 13;
                    continue;
                }
                18 => {
                    trail.push(Back::Open(2, st.open[2]));
                    st.open[2] = i;
                    pc = 17;
                    continue;
                }
                19 => {
                    trail.push(Back::Count(0, st.count[0]));
                    st.count[0] = 0;
                    pc = 3;
                    continue;
                }
                20 => {
                    trail.push(Back::Cap(1, st.caps[1]));
                    st.caps[1] = Some((st.open[1], i));
                    pc = 19;
                    continue;
                }
                21 => {
                    if let Some(c) = s[i..].chars().next() {
                        if !(matches!(c, '\\') || is_js_space(c)) {
                            i += c.len_utf8();
                            pc = 20;
                            continue;
                        }
                    }
                }
                22 => {
                    if i == 0 {
                        pc = 20;
                        continue;
                    }
                }
                23 => {
                    trail.push(Back::Try(22, i));
                    pc = 21;
                    continue;
                }
                24 => {
                    trail.push(Back::Open(1, st.open[1]));
                    st.open[1] = i;
                    pc = 23;
                    continue;
                }
                _ => unreachable!(),
            }
            match back(s, &mut trail, st, &mut i, &mut run) {
                Some(p) => pc = p,
                None => return false,
            }
        }
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }
}

// / +/g
mod r80 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, |s, i| past_run(s, i, |c| c == ' '))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c == ' ' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /\\?[${}\\]|\\\(|\\(?:eq)?ref\s*\{|\\U/
mod r81 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) || f3(s, i, st) || f11(s, i, st) || f12(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\U") && done(s, i + 2, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f8(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f10(s, i, st);
            st.start[0] = saved;
            found
        } || f6(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eq") && f9(s, i + 2, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f8(s, i, st);
        st.count[0] = count;
        found
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("ref") && f5(s, i + 3, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && done(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\(") && done(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '\\' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '$' | '{' | '}' | '\\') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^(eq)?ref\s*\{/
mod r82 {
    use super::*;

    type S = St<2, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f5(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f9(s, i, st);
            st.start[0] = saved;
            found
        } || f3(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f8(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eq") && f7(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f6(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f5(s, i, st);
        st.count[0] = count;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("ref") && f2(s, i + 3, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && done(s, i + 1, st)
    }
}

// /[${}\\]/
mod r83 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '$' | '{' | '}' | '\\'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '$' | '{' | '}' | '\\') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s*(?:([0-9A-F])|\{\s*([0-9A-F]+)\s*\})/
mod r84 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f13(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f12(s, i, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && f9(s, i + 1, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f7(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='F') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && done(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f2(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '0'..='9' | 'A'..='F') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /\n+/g
mod r85 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, |s, i| past_run(s, i, |c| c == '\n'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c == '\n' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /[1-9]/
mod r86 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '1'..='9'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '1'..='9') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^[a-z]/i
mod r87 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /(^|[^\\])(\\\\)*\\[a-z]+$/i
mod r88 {
    use super::*;

    type S = St<3, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        let mut trail = Trail::new();
        let mut i = i;
        let mut run = 0usize;
        let mut pc = 16;
        loop {
            match pc {
                0 => {
                    st.caps[0] = Some((st.open[0], i));
                    if !out.is_empty() {
                        out[..3].copy_from_slice(&st.caps);
                    }
                    return true;
                }
                1 => {
                    if i == s.len() {
                        pc = 0;
                        continue;
                    }
                }
                2 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(1, j, n, 1));
                        }
                        i = j;
                        pc = 1;
                        continue;
                    }
                }
                3 => {
                    if let Some(c) = s[i..].chars().next() {
                        if matches!(c, '\\') {
                            i += c.len_utf8();
                            pc = 2;
                            continue;
                        }
                    }
                }
                4 => {
                    trail.push(Back::Try(3, i));
                    pc = 6;
                    continue;
                }
                5 => {
                    if i != st.start[0] {
                        trail.push(Back::Count(0, st.count[0]));
                        st.count[0] += 1;
                        pc = 4;
                        continue;
                    }
                }
                6 => {
                    trail.push(Back::Start(0, st.start[0]));
                    st.start[0] = i;
                    pc = 10;
                    continue;
                }
                7 => {
                    trail.push(Back::Cap(2, st.caps[2]));
                    st.caps[2] = Some((st.open[2], i));
                    pc = 5;
                    continue;
                }
                8 => {
                    if let Some(c) = s[i..].chars().next() {
                        if matches!(c, '\\') {
                            i += c.len_utf8();
                            pc = 7;
                            continue;
                        }
                    }
                }
                9 => {
                    if let Some(c) = s[i..].chars().next() {
                        if matches!(c, '\\') {
                            i += c.len_utf8();
                            pc = 8;
                            continue;
                        }
                    }
                }
                10 => {
                    trail.push(Back::Open(2, st.open[2]));
                    st.open[2] = i;
                    pc = 9;
                    continue;
                }
                11 => {
                    trail.push(Back::Count(0, st.count[0]));
                    st.count[0] = 0;
                    pc = 4;
                    continue;
                }
                12 => {
                    trail.push(Back::Cap(1, st.caps[1]));
                    st.caps[1] = Some((st.open[1], i));
                    pc = 11;
                    continue;
                }
                13 => {
                    if i == 0 {
                        pc = 12;
                        continue;
                    }
                }
                14 => {
                    if let Some(c) = s[i..].chars().next() {
                        if !(matches!(c, '\\')) {
                            i += c.len_utf8();
                            pc = 12;
                            continue;
                        }
                    }
                }
                15 => {
                    trail.push(Back::Try(14, i));
                    pc = 13;
                    continue;
                }
                16 => {
                    trail.push(Back::Open(1, st.open[1]));
                    st.open[1] = i;
                    pc = 15;
                    continue;
                }
                _ => unreachable!(),
            }
            match back(s, &mut trail, st, &mut i, &mut run) {
                Some(p) => pc = p,
                None => return false,
            }
        }
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }
}

// /%(\d+|\{\d+\}|\{[a-z]+:%\d+(?:\|(?:%\{\d+\}|%.|[^}])*)+\}|.)/g
mod r89 {
    use super::*;

    type S = St<2, 2>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        let mut trail = Trail::new();
        let mut i = i;
        let mut run = 0usize;
        let mut pc = 33;
        loop {
            match pc {
                0 => {
                    st.caps[0] = Some((st.open[0], i));
                    if !out.is_empty() {
                        out[..2].copy_from_slice(&st.caps);
                    }
                    return true;
                }
                1 => {
                    trail.push(Back::Cap(1, st.caps[1]));
                    st.caps[1] = Some((st.open[1], i));
                    pc = 0;
                    continue;
                }
                2 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if c.is_ascii_digit() => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(1, j, n, 1));
                        }
                        i = j;
                        pc = 1;
                        continue;
                    }
                }
                3 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '}' {
                            i += c.len_utf8();
                            pc = 1;
                            continue;
                        }
                    }
                }
                4 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if c.is_ascii_digit() => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(3, j, n, 1));
                        }
                        i = j;
                        pc = 3;
                        continue;
                    }
                }
                5 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '{' {
                            i += c.len_utf8();
                            pc = 4;
                            continue;
                        }
                    }
                }
                6 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '}' {
                            i += c.len_utf8();
                            pc = 1;
                            continue;
                        }
                    }
                }
                7 => {
                    if st.count[0] >= 1 {
                        trail.push(Back::Try(6, i));
                    }
                    pc = 9;
                    continue;
                }
                8 => {
                    if i != st.start[0] {
                        trail.push(Back::Count(0, st.count[0]));
                        st.count[0] += 1;
                        pc = 7;
                        continue;
                    }
                }
                9 => {
                    trail.push(Back::Start(0, st.start[0]));
                    st.start[0] = i;
                    pc = 22;
                    continue;
                }
                10 => {
                    trail.push(Back::Try(8, i));
                    pc = 12;
                    continue;
                }
                11 => {
                    if i != st.start[1] {
                        trail.push(Back::Count(1, st.count[1]));
                        st.count[1] += 1;
                        pc = 10;
                        continue;
                    }
                }
                12 => {
                    trail.push(Back::Start(1, st.start[1]));
                    st.start[1] = i;
                    pc = 20;
                    continue;
                }
                13 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '}' {
                            i += c.len_utf8();
                            pc = 11;
                            continue;
                        }
                    }
                }
                14 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if c.is_ascii_digit() => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(13, j, n, 1));
                        }
                        i = j;
                        pc = 13;
                        continue;
                    }
                }
                15 => {
                    if s[i..].starts_with("%{") {
                        i += 2;
                        pc = 14;
                        continue;
                    }
                }
                16 => {
                    if let Some(c) = s[i..].chars().next() {
                        if is_dot(c) {
                            i += c.len_utf8();
                            pc = 11;
                            continue;
                        }
                    }
                }
                17 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '%' {
                            i += c.len_utf8();
                            pc = 16;
                            continue;
                        }
                    }
                }
                18 => {
                    if let Some(c) = s[i..].chars().next() {
                        if !(matches!(c, '}')) {
                            i += c.len_utf8();
                            pc = 11;
                            continue;
                        }
                    }
                }
                19 => {
                    trail.push(Back::Try(18, i));
                    pc = 17;
                    continue;
                }
                20 => {
                    trail.push(Back::Try(19, i));
                    pc = 15;
                    continue;
                }
                21 => {
                    trail.push(Back::Count(1, st.count[1]));
                    st.count[1] = 0;
                    pc = 10;
                    continue;
                }
                22 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '|' {
                            i += c.len_utf8();
                            pc = 21;
                            continue;
                        }
                    }
                }
                23 => {
                    trail.push(Back::Count(0, st.count[0]));
                    st.count[0] = 0;
                    pc = 7;
                    continue;
                }
                24 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if c.is_ascii_digit() => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(23, j, n, 1));
                        }
                        i = j;
                        pc = 23;
                        continue;
                    }
                }
                25 => {
                    if s[i..].starts_with(":%") {
                        i += 2;
                        pc = 24;
                        continue;
                    }
                }
                26 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, 'a'..='z') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(25, j, n, 1));
                        }
                        i = j;
                        pc = 25;
                        continue;
                    }
                }
                27 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '{' {
                            i += c.len_utf8();
                            pc = 26;
                            continue;
                        }
                    }
                }
                28 => {
                    if let Some(c) = s[i..].chars().next() {
                        if is_dot(c) {
                            i += c.len_utf8();
                            pc = 1;
                            continue;
                        }
                    }
                }
                29 => {
                    trail.push(Back::Try(28, i));
                    pc = 27;
                    continue;
                }
                30 => {
                    trail.push(Back::Try(29, i));
                    pc = 5;
                    continue;
                }
                31 => {
                    trail.push(Back::Try(30, i));
                    pc = 2;
                    continue;
                }
                32 => {
                    trail.push(Back::Open(1, st.open[1]));
                    st.open[1] = i;
                    pc = 31;
                    continue;
                }
                33 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '%' {
                            i += c.len_utf8();
                            pc = 32;
                            continue;
                        }
                    }
                }
                _ => unreachable!(),
            }
            match back(s, &mut trail, st, &mut i, &mut run) {
                Some(p) => pc = p,
                None => return false,
            }
        }
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }
}

// /^\{([a-z]+):%(\d+)\|(.*)\}$/
mod r90 {
    use super::*;

    type S = St<4, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f15(s, i, st) {
            if !out.is_empty() {
                out[..4].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f14(s, i, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && f13(s, i + 1, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f12(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f10(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(":%") && f9(s, i + 2, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f8(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f7(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f6(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("|") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f4(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f2(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /\s/
mod r91 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| is_js_space(c))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^(([a-z]+) ?|[\uD800-\uDBFF].|.)/i
mod r92 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f5(s, i, st) || f7(s, i, st) || f8(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if false => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f4(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f2(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, ' ') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /,/
mod r93 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c == ',')
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(",") && done(s, i + 1, st)
    }
}

// /\\$/
mod r94 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// / $/
mod r95 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(" ") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /[-*]/i
mod r96 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '*' | '-'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '*' | '-') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /[^0-9]/
mod r97 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| !(matches!(c, '0'..='9')))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '0'..='9')) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /[><VA.|=]/
mod r98 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '>' | '<' | 'V' | 'A' | '.' | '|' | '='))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '>' | '<' | 'V' | 'A' | '.' | '|' | '=') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^(?:[0-9]+(?:\{,\}[0-9]{3})*(?:\.[0-9]*)?|\.[0-9]+)/
mod r99 {
    use super::*;

    type S = St<1, 2>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        let mut trail = Trail::new();
        let mut i = i;
        let mut run = 0usize;
        let mut pc = 17;
        loop {
            match pc {
                0 => {
                    st.caps[0] = Some((st.open[0], i));
                    if !out.is_empty() {
                        out[..1].copy_from_slice(&st.caps);
                    }
                    return true;
                }
                1 => {
                    if st.count[0] < 1 {
                        trail.push(Back::Try(0, i));
                        pc = 3;
                        continue;
                    }
                    pc = 0;
                    continue;
                }
                2 => {
                    if i != st.start[0] {
                        trail.push(Back::Count(0, st.count[0]));
                        st.count[0] += 1;
                        pc = 1;
                        continue;
                    }
                }
                3 => {
                    trail.push(Back::Start(0, st.start[0]));
                    st.start[0] = i;
                    pc = 5;
                    continue;
                }
                4 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, '0'..='9') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n > 0 {
                        trail.push(Back::Fewer(2, j, n, 0));
                    }
                    i = j;
                    pc = 2;
                    continue;
                }
                5 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '.' {
                            i += c.len_utf8();
                            pc = 4;
                            continue;
                        }
                    }
                }
                6 => {
                    trail.push(Back::Count(0, st.count[0]));
                    st.count[0] = 0;
                    pc = 1;
                    continue;
                }
                7 => {
                    trail.push(Back::Try(6, i));
                    pc = 9;
                    continue;
                }
                8 => {
                    if i != st.start[1] {
                        trail.push(Back::Count(1, st.count[1]));
                        st.count[1] += 1;
                        pc = 7;
                        continue;
                    }
                }
                9 => {
                    trail.push(Back::Start(1, st.start[1]));
                    st.start[1] = i;
                    pc = 11;
                    continue;
                }
                10 => {
                    let mut j = i;
                    let mut n = 0usize;
                    while n < 3 {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, '0'..='9') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 3 {
                        if n > 3 {
                            trail.push(Back::Fewer(8, j, n, 3));
                        }
                        i = j;
                        pc = 8;
                        continue;
                    }
                }
                11 => {
                    if s[i..].starts_with("{,}") {
                        i += 3;
                        pc = 10;
                        continue;
                    }
                }
                12 => {
                    trail.push(Back::Count(1, st.count[1]));
                    st.count[1] = 0;
                    pc = 7;
                    continue;
                }
                13 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, '0'..='9') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(12, j, n, 1));
                        }
                        i = j;
                        pc = 12;
                        continue;
                    }
                }
                14 => {
                    let mut j = i;
                    let mut n = 0usize;
                    loop {
                        match s[j..].chars().next() {
                            Some(c) if matches!(c, '0'..='9') => {
                                j += c.len_utf8();
                                n += 1;
                            }
                            _ => break,
                        }
                    }
                    if n >= 1 {
                        if n > 1 {
                            trail.push(Back::Fewer(0, j, n, 1));
                        }
                        i = j;
                        pc = 0;
                        continue;
                    }
                }
                15 => {
                    if let Some(c) = s[i..].chars().next() {
                        if c == '.' {
                            i += c.len_utf8();
                            pc = 14;
                            continue;
                        }
                    }
                }
                16 => {
                    trail.push(Back::Try(15, i));
                    pc = 13;
                    continue;
                }
                17 => {
                    if i == 0 {
                        pc = 16;
                        continue;
                    }
                }
                _ => unreachable!(),
            }
            match back(s, &mut trail, st, &mut i, &mut run) {
                Some(p) => pc = p,
                None => return false,
            }
        }
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }
}

// /[0-9.,]/
mod r100 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '0'..='9' | '.' | ','))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '0'..='9' | '.' | ',') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /[a-zA-Z]/
mod r101 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, 'a'..='z' | 'A'..='Z'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\\/
mod r102 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && done(s, i + 1, st)
    }
}

// /\s+/g
mod r103 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, |s, i| past_run(s, i, |c| is_js_space(c)))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /\d/
mod r104 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c.is_ascii_digit())
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if c.is_ascii_digit() => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /&thinsp;/
mod r105 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("&thinsp;") && done(s, i + 8, st)
    }
}

// /withdelims$/
mod r106 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("withdelims") && f1(s, i + 10, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^\\above/
mod r107 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\above") && done(s, i + 6, st)
    }
}

// /^\\atop/
mod r108 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\atop") && done(s, i + 5, st)
    }
}

// /-?[0-9]+/
mod r109 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '-' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^([a-z]+)\s*=\s*('[^'\n]*'|"[^"\n]*"|[^ ,\n]*)[\s\n]*,?[\s\n]*/i
mod r110 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f19(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f18(s, i, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f17(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f16(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f15(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f14(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '=') => f13(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f12(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f7(s, i, st) || f10(s, i, st) || f11(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if !(matches!(c, '\n' | ' ' | ',')) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '"') => f9(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if !(matches!(c, '\n' | '"')) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '"') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '\'') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if !(matches!(c, '\n' | '\'')) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f5(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '\'') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f3(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}'..='\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, ',') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}'..='\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /[\s\n=]/
mod r111 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| (matches!(c, '\n' | '=') || is_js_space(c)))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, '\n' | '=') || is_js_space(c)) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^(['"])(.*)\1$/
mod r112 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '\'' | '"') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f4(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f2(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match st.caps[1] {
            Some((a, b)) => {
                let len = b - a;
                s[i..].starts_with(&s[a..b]) && f1(s, i + len, st)
            }
            None => f1(s, i, st),
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^((\\cr)[^a-zA-Z]|\\\\)/
mod r113 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f5(s, i, st) || f6(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\\\") && f1(s, i + 2, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f4(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\cr") && f3(s, i + 3, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f2(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^\s*\\text[^a-zA-Z]/
mod r114 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\text") && f1(s, i + 5, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /\s+$/
mod r115 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, |s, i| past_run(s, i, |c| is_js_space(c)))
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^\d+$/
mod r116 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /\\/
mod r117 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c == '\\')
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && done(s, i + 1, st)
    }
}

// /^([lcr]{1,3})?$/
mod r118 {
    use super::*;

    type S = St<2, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f3(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f7(s, i, st);
            st.start[0] = saved;
            found
        } || f1(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f6(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 3 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'l' | 'c' | 'r') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f5(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f4(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f3(s, i, st);
        st.count[0] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(\.\d+|\d+(\.\d*)?)(pt|em|ex|mu|px|in|cm|mm)$/
mod r119 {
    use super::*;

    type S = St<4, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f24(s, i, st) {
            if !out.is_empty() {
                out[..4].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f23(s, i, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f14(s, i, st) || f22(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f16(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f21(s, i, st);
            st.start[0] = saved;
            found
        } || f12(s, i, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f20(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f19(s, i + 1, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f18(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f17(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f16(s, i, st);
        st.count[0] = count;
        found
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f13(s, i + 1, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f12(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f11(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f3(s, i, st) || f4(s, i, st) || f5(s, i, st) || f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st) || f10(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("mm") && f2(s, i + 2, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("cm") && f2(s, i + 2, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("in") && f2(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("px") && f2(s, i + 2, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("mu") && f2(s, i + 2, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("ex") && f2(s, i + 2, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("em") && f2(s, i + 2, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pt") && f2(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^([a-z0-9]+|#[0-9a-f]{6}|#[0-9a-f]{3})$/i
mod r120 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f5(s, i, st) || f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '#') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 3 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='F' | 'a'..='f') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 3 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 3 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '#') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 6 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='F' | 'a'..='f') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 6 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 6 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[-a-z]+:/i
mod r121 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '-' | 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ':') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^[a-z]+|./i
mod r122 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) || f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\s*/
mod r123 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /;/
mod r124 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c == ';')
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(";") && done(s, i + 1, st)
    }
}

// /\s*,\s*/
mod r125 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, |s, i| past_run(s, i, |c| is_js_space(c)))
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(",") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(\d+(\.\d*)?|\.\d+)$/
mod r126 {
    use super::*;

    type S = St<3, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f14(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f13(s, i, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f10(s, i, st) || f12(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f11(s, i + 1, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f4(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f9(s, i, st);
            st.start[0] = saved;
            found
        } || f2(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f8(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f4(s, i, st);
        st.count[0] = count;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^\s*(\d+(\.\d*)?|\.\d+)\s*$/
mod r127 {
    use super::*;

    type S = St<3, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f16(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f15(s, i, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f14(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f11(s, i, st) || f13(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f12(s, i + 1, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f5(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f10(s, i, st);
            st.start[0] = saved;
            found
        } || f3(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f9(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f7(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f6(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f5(s, i, st);
        st.count[0] = count;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f2(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /=/
mod r128 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c == '=')
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("=") && done(s, i + 1, st)
    }
}

// /\*$/
mod r129 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("*") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /,/g
mod r130 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c == ',')
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(",") && done(s, i + 1, st)
    }
}

// /^\\([a-z]+|.)$/i
mod r131 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '\\') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(\d+),(\d+)$/
mod r132 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(",") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f3(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(\d+|0x[0-9A-F]+)$/i
mod r133 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f6(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '0') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'X' | 'x') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='F' | 'a'..='f') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /[\u{FDD0}-\u{FDEF}\u{FFFE}\u{FFFF}\u{1FFFE}\u{1FFFF}\u{2FFFE}\u{2FFFF}\u{3FFFE}\u{3FFFF}\u{4FFFE}\u{4FFFF}\u{5FFFE}\u{5FFFF}\u{6FFFE}\u{6FFFF}\u{7FFFE}\u{7FFFF}\u{8FFFE}\u{8FFFF}\u{9FFFE}\u{9FFFF}\u{AFFFE}\u{AFFFF}\u{BFFFE}\u{BFFFF}\u{CFFFE}\u{CFFFF}\u{DFFFE}\u{DFFFF}\u{EFFFE}\u{EFFFF}\u{FFFFE}\u{FFFFF}\u{10FFFE}\u{10FFFF}]/u
mod r134 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '\u{fdd0}'..='\u{fdef}' | '\u{fffe}' | '\u{ffff}' | '\u{1fffe}' | '\u{1ffff}' | '\u{2fffe}' | '\u{2ffff}' | '\u{3fffe}' | '\u{3ffff}' | '\u{4fffe}' | '\u{4ffff}' | '\u{5fffe}' | '\u{5ffff}' | '\u{6fffe}' | '\u{6ffff}' | '\u{7fffe}' | '\u{7ffff}' | '\u{8fffe}' | '\u{8ffff}' | '\u{9fffe}' | '\u{9ffff}' | '\u{afffe}' | '\u{affff}' | '\u{bfffe}' | '\u{bffff}' | '\u{cfffe}' | '\u{cffff}' | '\u{dfffe}' | '\u{dffff}' | '\u{efffe}' | '\u{effff}' | '\u{ffffe}' | '\u{fffff}' | '\u{10fffe}' | '\u{10ffff}'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '\u{fdd0}'..='\u{fdef}' | '\u{fffe}' | '\u{ffff}' | '\u{1fffe}' | '\u{1ffff}' | '\u{2fffe}' | '\u{2ffff}' | '\u{3fffe}' | '\u{3ffff}' | '\u{4fffe}' | '\u{4ffff}' | '\u{5fffe}' | '\u{5ffff}' | '\u{6fffe}' | '\u{6ffff}' | '\u{7fffe}' | '\u{7ffff}' | '\u{8fffe}' | '\u{8ffff}' | '\u{9fffe}' | '\u{9ffff}' | '\u{afffe}' | '\u{affff}' | '\u{bfffe}' | '\u{bffff}' | '\u{cfffe}' | '\u{cffff}' | '\u{dfffe}' | '\u{dffff}' | '\u{efffe}' | '\u{effff}' | '\u{ffffe}' | '\u{fffff}' | '\u{10fffe}' | '\u{10ffff}') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /[\x00-\x1f\x7f-\x9f "'>/=]/
mod r135 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' | ' ' | '"' | '\'' | '>' | '/' | '='))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' | ' ' | '"' | '\'' | '>' | '/' | '=') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^[ctb]$/
mod r136 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'c' | 't' | 'b') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /\\delimsize/g
mod r137 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\delimsize") && done(s, i + 10, st)
    }
}

// /^[-+]?(?:\d+(?:\.\d*)?|\.\d+)$/
mod r138 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f12(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '-' | '+') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f7(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f3(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f6(s, i, st);
            st.start[0] = saved;
            found
        } || f1(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f3(s, i, st);
        st.count[0] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /\\underset{\\lower2mu{(.*?)}}{\\overset{(.*?)}{\\long(.*?)}}/g
mod r139 {
    use super::*;

    type S = St<4, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f13(s, i, st) {
            if !out.is_empty() {
                out[..4].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\underset{\\lower2mu{") && f12(s, i + 20, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f11(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f10(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f9(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}}{\\overset{") && f8(s, i + 12, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f7(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f6(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}{\\long") && f4(s, i + 7, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f3(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f2(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}}") && done(s, i + 2, st)
    }
}

// /\\overset{(.*?)}{\\long(.*?)}/g
mod r140 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\overset{") && f8(s, i + 9, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f6(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}{\\long") && f4(s, i + 7, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f3(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f2(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && done(s, i + 1, st)
    }
}

// /\\rlap\{\\lower\.1em\{-\}\}\\raise\.1em\{\\tripledash\}/g
mod r141 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\rlap{\\lower.1em{-}}\\raise.1em{\\tripledash}") && done(s, i + 43, st)
    }
}

// /\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise\.2em\{\\tripledash\}\}-/g
mod r142 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{\\tripledash}}-") && done(s, i + 51, st)
    }
}

// /\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise.2em\{-\}\}\\tripledash/g
mod r143 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\rlap{\\lower.2em{-}}\\rlap{\\raise") && f2(s, i + 32, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("2em{-}}\\tripledash") && done(s, i + 18, st)
    }
}

// /\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))/g
mod r144 {
    use super::*;

    type S = St<2, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f18(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f17(s, i + 1, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f16(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == 'x' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f12(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f13(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f15(s, i, st);
            st.start[0] = saved;
            found
        } || f11(s, i, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("long") && f14(s, i + 4, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f13(s, i, st);
        st.count[0] = count;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        f5(s, i, st) || f6(s, i, st) || f8(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'R' | 'r') => f9(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("ightleft") && f4(s, i + 8, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'L' | 'l') => f7(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eftright") && f4(s, i + 8, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("right") && f4(s, i + 5, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("left") && f4(s, i + 4, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("harpoons") && f1(s, i + 8, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("arrow") && f1(s, i + 5, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^(.|[a-z]+)$/i
mod r145 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[0-9]+$/
mod r146 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[1-9]$/
mod r147 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '1'..='9') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^ +/
mod r148 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c == ' ' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /[a-z]+|./i
mod r149 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) || f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /\\[a-z]+$/i
mod r150 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, false, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '\\') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /[a-z]/i
mod r151 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| matches!(c, 'A'..='Z' | 'a'..='z'))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z' | 'a'..='z') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /\n/g
mod r152 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c == '\n')
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\n") && done(s, i + 1, st)
    }
}

// /[^_a-zA-Z0-9]/
mod r153 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| !(matches!(c, '_' | 'a'..='z' | 'A'..='Z' | '0'..='9')))
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '_' | 'a'..='z' | 'A'..='Z' | '0'..='9')) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\/(.*)\/([dgimsuvy]*)$/
mod r154 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f3(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'd' | 'g' | 'i' | 'm' | 's' | 'u' | 'v' | 'y') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// / /g
mod r155 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_char(s, from, last, out, |c| c == ' ')
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(" ") && done(s, i + 1, st)
    }
}

// /^(\d+(\.\d*)?|\.\d+),(\d+(\.\d*)?|\.\d+)$/
mod r156 {
    use super::*;

    type S = St<5, 2>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f27(s, i, st) {
            if !out.is_empty() {
                out[..5].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f26(s, i, st)
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f23(s, i, st) || f25(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f24(s, i + 1, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f16(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f17(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        st.count[1] < 1 && {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f22(s, i, st);
            st.start[1] = saved;
            found
        } || f15(s, i, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f21(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f20(s, i + 1, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f19(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f18(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f17(s, i, st);
        st.count[1] = count;
        found
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f14(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(",") && f13(s, i + 1, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f10(s, i, st) || f12(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f11(s, i + 1, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f4(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f9(s, i, st);
            st.start[0] = saved;
            found
        } || f2(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[4];
        st.open[4] = i;
        let found = f8(s, i, st);
        st.open[4] = saved;
        found
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[4];
        st.caps[4] = Some((st.open[4], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[4] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f4(s, i, st);
        st.count[0] = count;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^0x/
mod r157 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("0x") && done(s, i + 2, st)
    }
}

// /^(x[0-9A-Fa-f]+|[0-9]+)$/
mod r158 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f4(s, i, st) || f5(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("x") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='F' | 'a'..='f') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[0-9A-F]{1,6}$/
mod r159 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 6 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='F') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^'([0-7]{1,7}) ?/u
mod r160 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("'") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 7 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='7') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == ' ' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^"([0-9A-F]{1,6}) ?/
mod r161 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\"") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 6 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | 'A'..='F') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == ' ' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^`(?:(\\\S)|(.))/u
mod r162 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            if !out.is_empty() {
                out[..3].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("`") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f6(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !is_js_space(c) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^([0-9]{1,7}) ?/
mod r163 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            if !out.is_empty() {
                out[..2].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 7 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == ' ' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\\end\s*\{cases\*\}/
mod r164 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\end") && f2(s, i + 4, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{cases*}") && done(s, i + 8, st)
    }
}

// /^\\end\s*\{dcases\*\}/
mod r165 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\end") && f2(s, i + 4, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{dcases*}") && done(s, i + 9, st)
    }
}

// /^\\end\s*\{rcases\*\}/
mod r166 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\end") && f2(s, i + 4, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{rcases*}") && done(s, i + 9, st)
    }
}

// /^\\end\s*\{drcases\*\}/
mod r167 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            if !out.is_empty() {
                out[..1].copy_from_slice(&st.caps);
            }
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    pub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        search_with(s, from, last, out, true, at, next_char)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\end") && f2(s, i + 4, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{drcases*}") && done(s, i + 10, st)
    }
}
