//! Renders a formula to a debug SVG on stdout.
//!
//! cargo run -p math-core --example svg -- '\frac{a+b}{2}' [--text]

use math_core::{RenderOptions, Style, bundled_font, render_latex, svg::to_svg};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(latex) = args.next() else {
        eprintln!("usage: svg <latex> [--text]");
        std::process::exit(2);
    };
    let style = if args.any(|a| a == "--text") {
        Style::Text
    } else {
        Style::Display
    };
    let font = bundled_font();
    match render_latex(&latex, font, &RenderOptions { style }) {
        Ok(dl) => print!("{}", to_svg(&dl, font, 48.0)),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
