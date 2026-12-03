//! `render_latex_recover` with noerrors loaded, so that a formula with an
//! error is laid out too: no panic, no hang, no stack overflow, and a
//! [`Snapshot`] that keeps the IR's promises.
#![no_main]

use formula_core::{bundled_font, render_latex_recover};
use formula_core_fuzz::{check, decode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((mut options, latex)) = decode(data) else {
        return;
    };
    if !options.packages.iter().any(|p| p == "noerrors") {
        options.packages.push("noerrors".into());
    }
    if let Ok(rendered) = render_latex_recover(latex, &bundled_font(), &options) {
        check(&rendered.snapshot);
    }
});
