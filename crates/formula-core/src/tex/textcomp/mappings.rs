//! The token maps of MathJax's `textcomp` package, generated from MathJax
//! 4.1.3 by `scripts/gen-tex-maps.mjs`; do not edit.

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

/// `textcomp-macros`.
pub(crate) static TEXTCOMP_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "textasciicircum",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("^"))],
        ),
        (
            "textasciitilde",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("~"))],
        ),
        (
            "textasteriskcentered",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("*"))],
        ),
        (
            "textbackslash",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("\\"))],
        ),
        (
            "textbar",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("|"))],
        ),
        (
            "textbraceleft",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("{"))],
        ),
        (
            "textbraceright",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("}"))],
        ),
        (
            "textbullet",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("•"))],
        ),
        (
            "textdagger",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("†"))],
        ),
        (
            "textdaggerdbl",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("‡"))],
        ),
        (
            "textellipsis",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("…"))],
        ),
        (
            "textemdash",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("—"))],
        ),
        (
            "textendash",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("–"))],
        ),
        (
            "textexclamdown",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¡"))],
        ),
        (
            "textgreater",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed(">"))],
        ),
        (
            "textless",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("<"))],
        ),
        (
            "textordfeminine",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("ª"))],
        ),
        (
            "textordmasculine",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("º"))],
        ),
        (
            "textparagraph",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¶"))],
        ),
        (
            "textperiodcentered",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("·"))],
        ),
        (
            "textquestiondown",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¿"))],
        ),
        (
            "textquotedblleft",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("“"))],
        ),
        (
            "textquotedblright",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("”"))],
        ),
        (
            "textquoteleft",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("‘"))],
        ),
        (
            "textquoteright",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("’"))],
        ),
        (
            "textsection",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("§"))],
        ),
        (
            "textunderscore",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("_"))],
        ),
        (
            "textvisiblespace",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("␣"))],
        ),
        (
            "textacutedbl",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("˝"))],
        ),
        (
            "textasciiacute",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("´"))],
        ),
        (
            "textasciibreve",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("˘"))],
        ),
        (
            "textasciicaron",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("ˇ"))],
        ),
        (
            "textasciidieresis",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¨"))],
        ),
        (
            "textasciimacron",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¯"))],
        ),
        (
            "textgravedbl",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("˵"))],
        ),
        (
            "texttildelow",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("˷"))],
        ),
        (
            "textbaht",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("฿"))],
        ),
        (
            "textcent",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¢"))],
        ),
        (
            "textcolonmonetary",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("₡"))],
        ),
        (
            "textcurrency",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¤"))],
        ),
        (
            "textdollar",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("$"))],
        ),
        (
            "textdong",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("₫"))],
        ),
        (
            "texteuro",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("€"))],
        ),
        (
            "textflorin",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("ƒ"))],
        ),
        (
            "textguarani",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("₲"))],
        ),
        (
            "textlira",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("₤"))],
        ),
        (
            "textnaira",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("₦"))],
        ),
        (
            "textpeso",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("₱"))],
        ),
        (
            "textsterling",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("£"))],
        ),
        (
            "textwon",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("₩"))],
        ),
        (
            "textyen",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¥"))],
        ),
        (
            "textcircledP",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("℗"))],
        ),
        (
            "textcompwordmark",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("\u{200c}"))],
        ),
        (
            "textcopyleft",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("🄯"))],
        ),
        (
            "textcopyright",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("©"))],
        ),
        (
            "textregistered",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("®"))],
        ),
        (
            "textservicemark",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("℠"))],
        ),
        (
            "texttrademark",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("™"))],
        ),
        (
            "textbardbl",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("‖"))],
        ),
        (
            "textbigcircle",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("◯"))],
        ),
        (
            "textblank",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("␢"))],
        ),
        (
            "textbrokenbar",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¦"))],
        ),
        (
            "textdiscount",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⁒"))],
        ),
        (
            "textestimated",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("℮"))],
        ),
        (
            "textinterrobang",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("‽"))],
        ),
        (
            "textinterrobangdown",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⸘"))],
        ),
        (
            "textmusicalnote",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("♪"))],
        ),
        (
            "textnumero",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("№"))],
        ),
        (
            "textopenbullet",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("◦"))],
        ),
        (
            "textpertenthousand",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("‱"))],
        ),
        (
            "textperthousand",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("‰"))],
        ),
        (
            "textrecipe",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("℞"))],
        ),
        (
            "textreferencemark",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("※"))],
        ),
        (
            "textlangle",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("〈"))],
        ),
        (
            "textrangle",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("〉"))],
        ),
        (
            "textlbrackdbl",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⟦"))],
        ),
        (
            "textrbrackdbl",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⟧"))],
        ),
        (
            "textlquill",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⁅"))],
        ),
        (
            "textrquill",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⁆"))],
        ),
        (
            "textcelsius",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("℃"))],
        ),
        (
            "textdegree",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("°"))],
        ),
        (
            "textdiv",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("÷"))],
        ),
        (
            "textdownarrow",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("↓"))],
        ),
        (
            "textfractionsolidus",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⁄"))],
        ),
        (
            "textleftarrow",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("←"))],
        ),
        (
            "textlnot",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¬"))],
        ),
        (
            "textmho",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("℧"))],
        ),
        (
            "textminus",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("−"))],
        ),
        (
            "textmu",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("µ"))],
        ),
        (
            "textohm",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("Ω"))],
        ),
        (
            "textonehalf",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("½"))],
        ),
        (
            "textonequarter",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¼"))],
        ),
        (
            "textonesuperior",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¹"))],
        ),
        (
            "textpm",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("±"))],
        ),
        (
            "textrightarrow",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("→"))],
        ),
        (
            "textsurd",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("√"))],
        ),
        (
            "textthreequarters",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("¾"))],
        ),
        (
            "textthreesuperior",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("³"))],
        ),
        (
            "texttimes",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("×"))],
        ),
        (
            "texttwosuperior",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("²"))],
        ),
        (
            "textuparrow",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("↑"))],
        ),
        (
            "textborn",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("*"))],
        ),
        (
            "textdied",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("†"))],
        ),
        (
            "textdivorced",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⚮"))],
        ),
        (
            "textmarried",
            crate::tex::textcomp::configuration::insert as _,
            &[Arg::Str(Cow::Borrowed("⚭"))],
        ),
        (
            "textcentoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("¢")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textdollaroldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("$")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textzerooldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("0")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textoneoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("1")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "texttwooldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("2")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textthreeoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("3")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textfouroldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("4")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textfiveoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("5")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textsixoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("6")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textsevenoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("7")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "texteightoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("8")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
        (
            "textnineoldstyle",
            crate::tex::textcomp::configuration::insert as _,
            &[
                Arg::Str(Cow::Borrowed("9")),
                Arg::Str(Cow::Borrowed("-tex-oldstyle")),
            ],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "textcomp-macros",
        Some(&*TEXTCOMP_MACROS),
    )));
}
