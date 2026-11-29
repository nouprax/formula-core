//! mhchem's `\ce` and `\pu` (mhchemParser, then the TeX it writes) on any
//! argument: no panic, no hang, no stack overflow, and a display list
//! that keeps the IR's promises. The header's bit 0 of byte 0 picks
//! `\pu`; the other options are the defaults.
#![no_main]

use formula_core::{RenderOptions, bundled_font, render_latex};
use formula_core_fuzz::{HEADER, check};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() < HEADER {
        return;
    }
    let (head, rest) = data.split_at(HEADER);
    let Ok(arg) = std::str::from_utf8(rest) else {
        return;
    };
    let command = if head[0] & 1 != 0 { "pu" } else { "ce" };
    let options = RenderOptions {
        packages: vec!["mhchem".into()],
        ..RenderOptions::default()
    };
    if let Ok(list) = render_latex(&format!("\\{command}{{{arg}}}"), &bundled_font(), &options) {
        check(&list);
    }
});
