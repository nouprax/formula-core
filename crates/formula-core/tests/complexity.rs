//! The work a formula takes grows in step with it: rendering a formula
//! `k` times as large must not allocate more than about `k` times as many
//! bytes.
//!
//! Allocation is the measure because it is exact and the same on every
//! run, and because the superlinear work found so far (copying the rest of
//! the input on each expansion, a box's items moved into every enclosing
//! box, labels copied for every formula) is copying into new allocations.
//! Each case is rendered at a size and four times that size, and what the
//! larger takes beyond the smaller (with what an empty formula takes
//! subtracted) must be at most [`SLACK`] times four times as much.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use formula_core::{RenderOptions, Style, bundled_font, render_document, render_latex};

/// Counts the bytes each thread allocates, so that tests running at the
/// same time do not count each other's.
struct Counting;

thread_local! {
    static ALLOCATED: Cell<u64> = const { Cell::new(0) };
}

// SAFETY: every call is passed on to `System` unchanged; the count is a
// thread-local `Cell`, which does not allocate.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: as the caller guarantees for `layout`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` with `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(new_size);
        // SAFETY: as the caller guarantees for `ptr`, `layout`, `new_size`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

fn count(bytes: usize) {
    // `try_with`: the thread's count may already be gone as it exits.
    let _ = ALLOCATED.try_with(|a| a.set(a.get() + bytes as u64));
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// The bytes `f` allocates on this thread.
fn allocated(f: impl FnOnce()) -> u64 {
    let before = ALLOCATED.with(Cell::get);
    f();
    ALLOCATED.with(Cell::get) - before
}

/// How much more than linear the larger size may take: room for what
/// grows by doubling (a `Vec`'s capacity) and for parts of a formula that
/// do not grow with it.
const SLACK: f64 = 1.5;

/// `make(n)` and `make(4 * n)` rendered with `options` allocate in step
/// with their size.
fn grows_linearly(name: &str, n: usize, options: &RenderOptions, make: impl Fn(usize) -> String) {
    let font = bundled_font();
    let render = |latex: &str| {
        allocated(|| {
            let _ = std::hint::black_box(render_latex(latex, &font, options));
        })
    };
    // The cost of a formula at all (the parser's set-up, the layout's).
    let base = render("");
    let (small, large) = (make(n), make(4 * n));
    assert!(
        render_latex(&small, &font, options).is_ok()
            && render_latex(&large, &font, options).is_ok(),
        "{name}: does not render"
    );
    let small = render(&small).saturating_sub(base) as f64;
    let large = render(&large).saturating_sub(base) as f64;
    assert!(
        large <= SLACK * 4.0 * small,
        "{name}: {small} bytes at {n}, {large} at {} ({:.1} times)",
        4 * n,
        large / small
    );
}

fn display() -> RenderOptions {
    RenderOptions {
        style: Style::Display,
        ..Default::default()
    }
}

fn with_packages(packages: &[&str]) -> RenderOptions {
    RenderOptions {
        packages: packages.iter().map(|p| p.to_string()).collect(),
        ..display()
    }
}

/// `unit` written `n` times.
fn repeated(unit: &str) -> impl Fn(usize) -> String + '_ {
    move |n| unit.repeat(n)
}

#[test]
fn long_formulas_allocate_in_step_with_their_length() {
    for (unit, n) in [
        ("a+", 500),
        // A script's digit is split from the digits after it.
        ("x_1 ", 500),
        ("x^{2} ", 500),
        (r"\frac{a}{b}", 200),
        (r"\left(a\right)", 200),
        (r"\text{a $b$ c}", 200),
        (r"\begin{matrix}a&b\\c&d\end{matrix}", 100),
    ] {
        grows_linearly(unit, n, &display(), repeated(unit));
    }
    for (unit, n, packages) in [
        // What `\ce` writes is put in front of the rest of the formula.
        (r"\ce{H2O}", 200, &["mhchem"][..]),
        (r"\pu{1 kJ}", 200, &["mhchem"]),
        // Within `maxBuffer` (5 KiB), which these expansions check.
        (r"\qty(a)", 150, &["physics"]),
        (r"\Set{a}", 150, &["braket"]),
    ] {
        grows_linearly(unit, n, &with_packages(packages), repeated(unit));
    }
}

#[test]
fn long_text_allocates_in_step_with_its_length() {
    // Each math part of a text is read to its end once.
    grows_linearly(r"\text{$a$}", 200, &display(), |n| {
        format!(r"\text{{{}}}", "$a$ ".repeat(n))
    });
}

#[test]
fn deep_formulas_allocate_in_step_with_their_depth() {
    // Within the parser's nesting limit: each level's items are not moved
    // again into every level around it. (Nested arguments, `\frac{a}{\frac
    // ...}`, are read once per level, as TeX reads a macro's arguments:
    // see "Work in step with the formula" in docs/mathjax-architecture.md.)
    for (open, close) in [
        ("{a+", "}"),
        ("x^{", "}"),
        ("a_{b}^{", "}"),
        (r"\left(", r"\right)"),
        (r"\color{red}{a+", "}"),
        (r"\begin{matrix}a\\", r"\end{matrix}"),
    ] {
        grows_linearly(open, 50, &display(), |n| {
            format!("{}x{}", open.repeat(n), close.repeat(n))
        });
    }
}

#[test]
fn deep_formulas_allocate_in_step_with_what_they_draw() {
    // Some constructs draw more per level the deeper they nest: a radical
    // or brace as tall or wide as what it holds is drawn with as many
    // repeated pieces (as TeX's extensible characters are). The bytes
    // allocated per item drawn stay the same.
    let font = bundled_font();
    let options = display();
    for (open, close) in [
        (r"\sqrt{", "}"),
        (r"\overbrace{a+", "}"),
        (r"\xrightarrow{", "}"),
    ] {
        let make = |n: usize| format!("{}x{}", open.repeat(n), close.repeat(n));
        let base = allocated(|| {
            let _ = std::hint::black_box(render_latex("", &font, &options));
        });
        let per_item = |n: usize| {
            let latex = make(n);
            let mut items = 0;
            let bytes = allocated(|| {
                items = render_latex(&latex, &font, &options).map_or(0, |s| s.emit_tape().count());
            });
            assert!(items > 0, "{open}: does not render");
            bytes.saturating_sub(base) as f64 / items as f64
        };
        let (small, large) = (per_item(25), per_item(100));
        assert!(
            large <= SLACK * small,
            "{open}: {small:.0} bytes per item at 25, {large:.0} at 100"
        );
    }
}

#[test]
fn long_documents_allocate_in_step_with_their_length() {
    // Each formula is laid out with the labels known, not a copy of them.
    let font = bundled_font();
    let options = display();
    let document = |n: usize| -> Vec<String> {
        (0..n)
            .map(|i| format!(r"a\tag{{{i}}}\label{{l{i}}}\ref{{l0}}"))
            .collect()
    };
    let render = |formulas: &[String]| {
        let formulas: Vec<(&str, Style)> = formulas
            .iter()
            .map(|f| (f.as_str(), Style::Display))
            .collect();
        allocated(|| {
            let _ = std::hint::black_box(render_document(&formulas, &font, &options));
        })
    };
    let base = render(&[]);
    let n = 300;
    let small = render(&document(n)).saturating_sub(base) as f64;
    let large = render(&document(4 * n)).saturating_sub(base) as f64;
    assert!(
        large <= SLACK * 4.0 * small,
        "{small} bytes for {n} formulas, {large} for {} ({:.1} times)",
        4 * n,
        large / small
    );
}
