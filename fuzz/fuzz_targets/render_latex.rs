//! `render_latex` on any formula and options: no panic, no hang, no
//! stack overflow, and a [`Snapshot`] that keeps the IR's promises.
//! `render_latex_recover` must agree with it where it succeeds, and the
//! formula's line-break segments and debug SVG must be made without a
//! panic.
#![no_main]

use formula_core::svg::to_svg;
use formula_core::{bundled_font, render_latex, render_latex_recover, render_latex_segments};
use formula_core_fuzz::{check, decode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((options, latex)) = decode(data) else {
        return;
    };
    let font = &bundled_font();
    if let Ok(snap) = render_latex(latex, font, &options) {
        check(&snap);
        let recovered = render_latex_recover(latex, font, &options)
            .expect("render_latex_recover fails where render_latex does not");
        assert!(recovered.error.is_none(), "{:?}", recovered.error);
        assert_eq!(recovered.snapshot, snap);
        let _ = to_svg(&snap, font, 16.0);
        let _ = render_latex_segments(latex, font, &options);
    }
});
