//! Renders a formula to a debug SVG on stdout.
//!
//! cargo run -p mathcore --example svg -- '\frac{a+b}{2}' [--text]

use mathcore::{RenderOptions, StubFont, Style, render_latex, svg::to_svg};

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
    match render_latex(&latex, &StubFont::default(), &RenderOptions { style }) {
        Ok(dl) => print!("{}", to_svg(&dl, 48.0)),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
