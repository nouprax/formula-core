//! `render_document_recover` on formulas that share a document's state
//! (`\newcommand`, `\label`, setoptions' `\setOptions`, equation numbers),
//! the formulas separated by NUL bytes, with noerrors loaded: no panic, no
//! hang, no stack overflow, a result for each formula, and [`Snapshot`]s
//! that keep the IR's promises.
#![no_main]

use formula_core::{Style, bundled_font, render_document_recover};
use formula_core_fuzz::{check, decode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((mut options, text)) = decode(data) else {
        return;
    };
    if !options.packages.iter().any(|p| p == "noerrors") {
        options.packages.push("noerrors".into());
    }
    let formulas: Vec<(&str, Style)> = text
        .split('\0')
        .enumerate()
        .map(|(i, f)| {
            (
                f,
                if i % 2 == 0 {
                    options.style
                } else {
                    Style::Text
                },
            )
        })
        .collect();
    let results = render_document_recover(&formulas, &bundled_font(), &options);
    assert_eq!(results.len(), formulas.len());
    for rendered in results.iter().flatten() {
        check(&rendered.snapshot);
    }
});
