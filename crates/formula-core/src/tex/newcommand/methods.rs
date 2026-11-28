//! MathJax's `newcommand/NewcommandMethods.ts`.

use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, PResult};

/// A method not yet translated.
macro_rules! pending {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("`", stringify!($name), "`: not yet translated.")]
            pub fn $name(_parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
                Err(TexError::new("NotYet", "%1 is not yet translated", &[name]))
            }
        )*
    };
}

pending!(new_command, new_environment, macro_def, r#let);
