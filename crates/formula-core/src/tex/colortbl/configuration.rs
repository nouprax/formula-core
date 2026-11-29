//! MathJax's `colortbl/ColortblConfiguration.ts`.

use crate::display::Color;
use crate::tex::base::items::ArrayItem;
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::stack_item::StackItem;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// `ColorData`: the colors for the current cell and row, and each column.
#[derive(Debug, Clone, Default)]
pub(crate) struct ColorData {
    pub cell: Option<Color>,
    pub row: Option<Color>,
    pub col: Vec<Option<Color>>,
}

/// The colorable arrays open in the formula, and a `\cellcolor` for the
/// innermost one's cell from an argument parsed apart.
#[derive(Debug, Default)]
pub(crate) struct Cells {
    pub open: usize,
    pub pending: Option<Color>,
}

/// `TableColor`: `\cellcolor`, `\rowcolor`, `\columncolor`
/// (`[model]{color}`, and `\columncolor`'s overhangs `[left][right]`, which
/// are ignored), in a colorable array (`ColorArrayItem`).
fn table_color(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let kind = args
        .first()
        .and_then(Arg::as_str)
        .unwrap_or("cell")
        .to_string();
    let model = parser.get_brackets_or(name, "")?.to_string();
    let def = parser.get_arg(name)?.to_string();
    let color = crate::tex::color::methods::get_color(parser, &model, &def)?;
    let cs = parser.current_cs.clone();
    let unsupported = || TexError::new("UnsupportedTableColor", "Unsupported use of %1", &[&cs]);
    // The alignment the command is in, also inside a group in its cell
    // (colortbl's `\gdef`; MathJax's is the top item only).
    let mut depth = 1;
    while parser.stack.top(depth).is_some_and(|t| {
        !t.as_any().is::<ArrayItem>() && !t.as_any().is::<crate::tex::base::items::EqnArrayItem>()
    }) {
        depth += 1;
    }
    let Some(top) = parser.stack.top_mut(depth) else {
        // In an argument parsed apart (`\frac{\cellcolor{red}a}{b}`): the
        // cell of the innermost colorable array open, when it ends.
        let open = parser
            .configuration
            .formula_data("colortbl", Cells::default, |c| c.open);
        if kind != "cell" || open == 0 {
            return Err(unsupported());
        }
        parser
            .configuration
            .formula_data("colortbl", Cells::default, |c| c.pending = Some(color));
        return DONE;
    };
    let array = top
        .downcast_mut::<ArrayItem>()
        .filter(|a| a.color.is_some())
        .ok_or_else(unsupported)?;
    let n = array.row.len();
    let rows = array.table.cells.len();
    let size = array.base().size();
    let data = array.color.as_mut().expect("a colorable array");
    match kind.as_str() {
        "col" => {
            if rows > 0 && data.col.get(n).copied().flatten() != Some(color) {
                return Err(TexError::new(
                    "ColumnColorNotTop",
                    "%1 must be in the top row or preamble",
                    &[name],
                ));
            }
            if data.col.len() <= n {
                data.col.resize(n + 1, None);
            }
            data.col[n] = Some(color);
            if !parser.get_brackets_or(name, "")?.is_empty() {
                parser.get_brackets_or(name, "")?;
            }
        }
        "row" => {
            data.row = Some(color);
            if size > 0 || n > 0 {
                return Err(TexError::new(
                    "RowColorNotFirst",
                    "%1 must be at the beginning of a row",
                    &[name],
                ));
            }
        }
        _ => data.cell = Some(color),
    }
    DONE
}

static COLORTBL: std::sync::LazyLock<crate::tex::token_map::Table<crate::tex::token::Macro>> =
    std::sync::LazyLock::new(|| {
        use std::borrow::Cow;
        crate::tex::token_map::macro_map(&[
            (
                "cellcolor",
                table_color as _,
                &[Arg::Str(Cow::Borrowed("cell"))],
            ),
            (
                "rowcolor",
                table_color as _,
                &[Arg::Str(Cow::Borrowed("row"))],
            ),
            (
                "columncolor",
                table_color as _,
                &[Arg::Str(Cow::Borrowed("col"))],
            ),
        ])
    });

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "colortbl",
        Some(&*COLORTBL),
    )));
}

/// `ColorArrayItem`: an array item with colors.
fn color_array_item() -> Box<dyn StackItem> {
    let mut item = ArrayItem::default();
    item.color = Some(ColorData::default());
    Box::new(item)
}

/// `ColortblConfiguration`, at priority 10, after base (whose array item
/// it replaces). The color package's data, which its colors are looked up
/// in, is made when first used.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "colortbl",
    handler: &[(HandlerType::Macro, &["colortbl"])],
    items: &[("array", color_array_item)],
    maps,
    priority: Some(10),
    ..Configuration::EMPTY
};
