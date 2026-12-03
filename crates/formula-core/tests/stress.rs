//! Stress tests, which double as a record of what the engine withstands.
//!
//! Every case is rendered through the public API on a thread with a 2 MiB
//! stack (a spawned thread's default), in whatever build the tests run in
//! (a debug build's frames are the largest). Each must render or return an
//! error: never overflow the stack, never panic, and finish in time in step
//! with its size. The thread is named after the case, so a stack overflow,
//! which aborts the process, names the case that caused it.
//!
//! - Deep nesting: constructs that `render.rs`'s deepest-formula test
//!   leaves out, nested to and past the parser's limit.
//! - Self-reference: definitions whose use leads back to themselves.
//! - Random formulas: from a fixed seed, constructs that recurse into one
//!   another (definitions' expansions, text math, tags and tag forms,
//!   references, `\Aboxed`'s measures, `spreadlines`) mixed at random.

use std::time::{Duration, Instant};

use formula_core::{RenderOptions, Style, bundled_font, render_document, render_latex};

const STACK: usize = 2 << 20;

/// The longest a case may take, a generous bound for a debug build on a
/// slow machine: what fails it is work that grows faster than the input.
const TIME: Duration = Duration::from_secs(10);

/// Renders `latex` in `style` on a 2 MiB stack; whether it rendered.
fn render_on_small_stack(name: &str, latex: String, style: Style) -> bool {
    let name: String = name.chars().take(60).collect();
    let thread = std::thread::Builder::new()
        .name(name.clone())
        .stack_size(STACK)
        .spawn(move || {
            let start = Instant::now();
            let options = RenderOptions {
                style,
                ..Default::default()
            };
            let rendered = render_latex(&latex, &bundled_font(), &options).is_ok();
            (rendered, start.elapsed())
        })
        .unwrap();
    match thread.join() {
        Ok((rendered, elapsed)) => {
            assert!(elapsed < TIME, "{name}: took {elapsed:?}");
            rendered
        }
        Err(_) => panic!("{name}: panicked"),
    }
}

/// `x` in `n` nestings of `open` ... `close`.
fn nested(open: &str, close: &str, n: usize) -> String {
    format!("{}x{}", open.repeat(n), close.repeat(n))
}

#[test]
fn deep_nesting_renders_or_is_an_error() {
    // Constructs `the_deepest_formulas_that_parse_render` (in render.rs)
    // leaves out, each nested as deep as the parser takes and past it, in
    // display and text style.
    for (open, close) in [
        ("x_{", "}"),
        (r"\cfrac{a}{", "}"),
        (r"\overbrace{", "}^a"),
        (r"\widetilde{", "}"),
        (r"\colorbox{red}{$", "$}"),
        (r"\text{a $", "$ b}"),
        (r"\parbox{4em}{a $", "$}"),
        (r"\cancel{", "}"),
        (r"\enclose{circle}{", "}"),
        (r"\mathchoice{a}{b}{c}{", "}"),
        (r"\overunderset{a}{b}{", "}"),
        (r"\xrightarrow[{", "}]{a}"),
        (r"\mathmakebox[2em]{", "}"),
        (r"\smash{", "}"),
        (r"\splitfrac{a}{", "}"),
        (r"\bra{", "}"),
        (r"\set{", "}"),
        // A paired delimiter's expansions nest as deep as nesting goes.
        (r"\pq*{", "}"),
        (r"\begin{pmatrix}a&", r"\end{pmatrix}"),
        (r"\begin{cases}", r"&a\end{cases}"),
        (r"\cases{", "&x}"),
        (r"\begin{aligned}", r"&=a\end{aligned}"),
        (r"\begin{gathered}", r"\end{gathered}"),
        (r"\begin{multlined}a\\", r"\end{multlined}"),
        (r"\begin{spreadlines}{1em}", r"\end{spreadlines}"),
    ] {
        let prefixed = |n| {
            format!(
                r"\DeclarePairedDelimiter{{\pq}}{{(}}{{)}}{}",
                nested(open, close, n)
            )
        };
        // The most levels that parse.
        let (mut ok, mut too_deep) = (1, 1000);
        while too_deep - ok > 1 {
            let n = (ok + too_deep) / 2;
            match render_latex(&prefixed(n), &bundled_font(), &RenderOptions::default()) {
                Ok(_) => ok = n,
                Err(_) => too_deep = n,
            }
        }
        assert!(ok > 100, "{open}: {ok}");
        for style in [Style::Text, Style::Display] {
            assert!(
                render_on_small_stack(&format!("{ok} x {open}"), prefixed(ok), style),
                "{open}"
            );
            assert!(
                !render_on_small_stack(&format!("{too_deep} x {open}"), prefixed(too_deep), style),
                "{open}: {too_deep}"
            );
        }
    }
}

#[test]
fn self_reference_ends() {
    for (name, latex) in [
        (
            "paired delimiter in its own body",
            r"\DeclarePairedDelimiterX{\p}[1]{(}{)}{\p{#1}}\p{x}",
        ),
        (
            "paired delimiter in its own delimiters",
            r"\DeclarePairedDelimiter{\p}{\p}{)}\p{x}",
        ),
        (
            "two paired delimiters in each other",
            r"\DeclarePairedDelimiterX{\p}[1]{(}{)}{\q{#1}}\DeclarePairedDelimiterX{\q}[1]{[}{]}{\p{#1}}\p{x}",
        ),
        (
            "column type in its own definition",
            r"\newcolumntype{Q}{QQ}\begin{array}{Q}a\end{array}",
        ),
        (
            "two column types in each other",
            r"\newcolumntype{Q}{R}\newcolumntype{R}{Q}\begin{array}{Q}a\end{array}",
        ),
        (
            "column type repeated",
            r"\newcolumntype{Q}{*{50}{c}}\newcolumntype{R}{*{50}{Q}}\begin{array}{R}a\end{array}",
        ),
        (
            "tag form with an eqref",
            r"\newtagform{r}{$\eqref{e}$}{}\usetagform{r}x\tag{1}\label{e}",
        ),
        ("tag with its own reference", r"x\tag{$\ref{e}$}\label{e}"),
        (
            "tag form defining a tag form",
            r"\newtagform{r}{$\newtagform{s}{(}{)}\usetagform{s}$}{}\usetagform{r}x\tag{1}",
        ),
        (
            "text math defining what it uses",
            r"\text{$\DeclarePairedDelimiter{\p}{(}{)}\p{\text{$\p{x}$}}$}",
        ),
        (
            "delimiter defining one that uses it",
            r"\DeclarePairedDelimiterX{\p}[0]{(}{)}{\DeclarePairedDelimiterX{\q}[0]{(}{)}{\p}\q}\p",
        ),
        (
            "delimiter defining a tag form that uses it",
            r"\DeclarePairedDelimiterX{\p}[0]{(}{)}{\newtagform{t}{$\p$}{}}\p",
        ),
        (
            "delimiter tagging with itself",
            r"\DeclarePairedDelimiterX{\p}[0]{(}{)}{\tag{$\p$}}\p",
        ),
        (
            "delimiter boxing itself",
            r"\DeclarePairedDelimiterX{\p}[0]{(}{)}{\begin{aligned}\Aboxed{\p&x}\end{aligned}}\p",
        ),
        (
            "delimiter in a box of its own Aboxed command",
            r"\MakeAboxedCommand\Ab\fbox\DeclarePairedDelimiterX{\p}[0]{(}{)}{\begin{aligned}\Ab{\p&x}\end{aligned}}\p",
        ),
        (
            "delimiter making an Aboxed command of its name",
            r"\DeclarePairedDelimiterX{\p}[0]{(}{)}{\MakeAboxedCommand\p\fbox}\p",
        ),
        (
            "Aboxed in Aboxed",
            r"\begin{align}\Aboxed{\Aboxed{a&=b}&=c}\end{align}",
        ),
        (
            "extensible arrow in its labels",
            r"\Newextarrow{\xa}{5,5}{0x2192}\xa{\xa{\xa{x}}}",
        ),
    ] {
        for style in [Style::Text, Style::Display] {
            render_on_small_stack(name, latex.to_string(), style);
        }
    }
}

#[test]
fn deep_formulas_render_on_a_small_stack() {
    // Parsing and layout go deeper on a stack of calls on the heap, not on
    // the machine's (`stack`), so even a 256 KiB thread takes the deepest
    // formulas and the deepest recursion through definitions, which needed
    // more than 1 MiB of stack in a debug build when they recursed.
    for (name, latex) in [
        ("399 groups", nested("{", "}", 399)),
        ("266 radicals", nested(r"\enclose{radical}{", "}", 266)),
        (
            "130 matrices",
            nested(r"\begin{matrix}", r"\end{matrix}", 130),
        ),
        (
            "delimiter tagging with itself",
            r"\DeclarePairedDelimiterX{\p}[0]{(}{)}{\tag{$\p$}}\p".to_string(),
        ),
    ] {
        let thread = std::thread::Builder::new()
            .name(name.into())
            .stack_size(256 << 10)
            .spawn(move || {
                let options = RenderOptions {
                    style: Style::Display,
                    ..Default::default()
                };
                render_latex(&latex, &bundled_font(), &options).map(|_| ())
            })
            .unwrap();
        let result = thread.join().unwrap_or_else(|_| panic!("{name}: panicked"));
        if name.starts_with("delimiter") {
            assert!(result.is_err(), "{name}");
        } else {
            assert!(result.is_ok(), "{name}: {result:?}");
        }
    }
}

/// splitmix64: a small generator, the same on every platform.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[(self.next() % from.len() as u64) as usize]
    }
}

/// What the random formulas define first, for their parts to use.
const PRELUDE: &str = r"\DeclarePairedDelimiter{\pq}{(}{)}\DeclarePairedDelimiterX{\px}[1]{\langle}{\rangle}{#1\delimsize\vert\pq{#1}}\definecolor{c}{named}{red}\newcolumntype{L}{>{\left(}c<{\right)}}\newtagform{b}{[$\pq{\ref{e}}$}{]}";

const LEAVES: &[&str] = &[
    "x",
    "a+b",
    r"\alpha",
    "1",
    r"\pq{x}",
    r"\px{y}",
    r"\ref{e}",
    r"\eqref{e}",
    r"\text{t}",
    r"\sum",
];

/// Templates with a hole (`#`) for each part, filled at random.
const NODES: &[&str] = &[
    "{#}",
    "x^{#}",
    "{#}_{#}^{#}",
    r"\frac{#}{#}",
    r"\sqrt{#}",
    r"\left(#\right)",
    r"\left(#\middle|#\right)",
    r"\text{a $#$ b}",
    r"\pq*{#}",
    r"\pq[\big]{#}",
    r"\px{#}",
    r"\boxed{#}",
    r"\textcolor{c}{#}",
    r"{\color{c}#}",
    r"\begin{matrix}#&#\\#\end{matrix}",
    r"\begin{array}{L}#\\#\end{array}",
    r"\begin{cases}#&#\end{cases}",
    r"\begin{aligned}#&=#\\#\end{aligned}",
    r"\begin{multlined}#\\#\end{multlined}",
    r"\begin{spreadlines}{1em}#\end{spreadlines}",
    r"\prescript{#}{#}{#}",
    r"\adjustlimits\lim_{#}\sup_{#}",
    r"\mathllap{#}",
    r"\mathclap{#}",
    r"\overbrace{#}^{#}",
    r"\fbox{$#$}",
    r"\cancelto{#}{#}",
    r"\enclose{circle}{#}",
    r"\mathchoice{#}{#}{#}{#}",
    r"\substack{#\\#}",
    r"\parbox{3em}{a $#$}",
    r"\bra{#}",
    r"\set{#\mid #}",
    r"\xrightarrow[{#}]{#}",
    r"\sideset{_{#}}{^{#}}\sum",
    r"\phantom{#}",
    r"\smash{#}",
];

/// A part `depth` levels deep at most.
fn part(random: &mut Random, depth: u32) -> String {
    if depth == 0 || random.next() % 5 == 0 {
        return random.pick(LEAVES).to_string();
    }
    let template = random.pick(NODES);
    let mut out = String::new();
    for piece in template.split_inclusive('#') {
        match piece.strip_suffix('#') {
            Some(text) => {
                out.push_str(text);
                out.push_str(&part(random, depth - 1));
            }
            None => out.push_str(piece),
        }
    }
    out
}

/// A formula of parts `depth` deep, in-line or in a display environment,
/// after [`PRELUDE`] (which defines what it uses): `lead` first in it, and
/// its label `label`.
fn formula(random: &mut Random, depth: u32, lead: &str, label: &str) -> (String, Style) {
    let mut p = || part(random, depth);
    let (a, b, c, d) = (p(), p(), p(), p());
    let a = format!("{lead}{a}");
    let usetagform = if random.next() % 2 == 0 {
        r"\usetagform{b}"
    } else {
        ""
    };
    let (body, style) = match random.next() % 7 {
        0 => (format!("{a}{b}"), Style::Text),
        1 => (
            format!(r"{a}\tag{{${b}$}}\label{{{label}}}"),
            Style::Display,
        ),
        2 => (
            format!(
                r"\begin{{align}}{a}&={b}\tag{{${c}$}}\label{{{label}}}\\\Aboxed{{{{{c}}}&={{{d}}}}}\\\MoveEqLeft {d}&={a}\\\ArrowBetweenLines {b}&={c}\end{{align}}"
            ),
            Style::Display,
        ),
        3 => (
            format!(
                r"\begin{{spreadlines}}{{2pt}}\begin{{gather}}{a}\label{{{label}}}\\{b}\tag*{{${c}$}}\end{{gather}}\end{{spreadlines}}"
            ),
            Style::Display,
        ),
        4 => (
            format!(r"\eqalignno{{{a}&{b}&{c}\cr {d}&{a}&\cr}}"),
            Style::Display,
        ),
        5 => (
            format!(
                r"\begin{{alignat}}{{2}}{a}&={b}&{c}&={d}\\\shortvdotswithin{{=}}{a}&={b}\end{{alignat}}"
            ),
            Style::Display,
        ),
        _ => (
            format!(r"\begin{{multline}}{a}\\{b}\\{c}\label{{{label}}}\end{{multline}}"),
            Style::Display,
        ),
    };
    (format!("{usetagform}{body}"), style)
}

#[test]
fn random_formulas_render_or_are_errors() {
    let mut random = Random(0x5EED);
    let mut rendered = 0;
    let cases = 300;
    for case in 0..cases {
        let depth = 2 + (case % 5) as u32;
        let (latex, style) = formula(&mut random, depth, "", "e");
        let latex = format!("{PRELUDE}{latex}");
        if render_on_small_stack(&format!("random {case}"), latex, style) {
            rendered += 1;
        }
    }
    // Most are valid (some are not: a double superscript, say): the
    // generator exercises layout, not only errors.
    assert!(rendered * 4 >= cases * 3, "{rendered} of {cases} rendered");
}

#[test]
fn definitions_carry_across_a_long_document() {
    // A document whose formulas each use what the one before defined and
    // define something of their own; the last uses the first's. The
    // definitions carried along do not grow the work of each.
    let name = |i: usize| -> String {
        // `\da`, `\db`, ..., `\dba`, ...: letters only, as a control word.
        let mut letters = String::new();
        let mut n = i;
        loop {
            letters.insert(0, char::from(b'a' + (n % 26) as u8));
            n /= 26;
            if n == 0 {
                break;
            }
        }
        format!(r"\d{letters}")
    };
    let count = 60;
    let mut random = Random(0xD0C);
    // The prelude once, in a formula that renders: its definitions last,
    // and declaring a command again is an error.
    let mut formulas = vec![(
        format!(
            r"{PRELUDE}\DeclarePairedDelimiter{{{}}}{{(}}{{)}}x",
            name(0)
        ),
        Style::Text,
    )];
    for i in 1..count {
        // Each label once in a document.
        let (latex, style) = formula(
            &mut random,
            3,
            &format!("{}{{x}}", name(i - 1)),
            &format!("e{i}"),
        );
        let define = format!(r"\DeclarePairedDelimiter{{{}}}{{(}}{{)}}", name(i));
        formulas.push((format!("{define}{latex}"), style));
    }
    formulas.push((format!("{}{{x}}", name(0)), Style::Text));
    let thread = std::thread::Builder::new()
        .name("long document".into())
        .stack_size(STACK)
        .spawn(move || {
            let start = Instant::now();
            let refs: Vec<(&str, Style)> = formulas.iter().map(|(l, s)| (l.as_str(), *s)).collect();
            let results = render_document(&refs, &bundled_font(), &RenderOptions::default());
            let rendered: Vec<bool> = results.iter().map(|r| r.is_ok()).collect();
            (rendered, start.elapsed())
        })
        .unwrap();
    let (rendered, elapsed) = thread.join().expect("long document: panicked");
    assert_eq!(rendered.len(), count + 1);
    // Most render (the random parts may not), and the last, which uses
    // what the first defined, does.
    let ok = rendered.iter().filter(|&&r| r).count();
    assert!(ok * 4 >= count * 3, "{ok} of {count} rendered");
    assert!(rendered[count], "the first formula's definition is lost");
    assert!(elapsed < TIME, "long document: took {elapsed:?}");
}

#[test]
fn macros_that_call_themselves_are_errors() {
    // Each call nests one level deeper, many in an argument parsed apart
    // (`\frac`'s numerator): the nesting bound ends them, on a small stack
    // and in bounded memory, as an error.
    for latex in [
        r"\def\x{\frac{\x}{1}}\x",
        r"\def\x{\sqrt{\x}}\x",
        r"\def\x{x^{\x}}\x",
        r"\def\x{{\x}}\x",
        r"\def\x{\text{$\x$}}\x",
        r"\newcommand{\x}{\boxed{\x}}\x",
        r"\def\x{\left(\x\right)}\x",
    ] {
        assert!(
            !render_on_small_stack(latex, latex.to_string(), Style::Display),
            "{latex}"
        );
    }
}

#[test]
fn groups_nested_in_text_are_bounded() {
    // Each `{` in text is a level of nesting (its text is a row of its
    // own): nested past the bound it is an error, on a small stack.
    let nested = |n: usize| format!(r"\text{{{}x{}}}", r"{\large ".repeat(n), "}".repeat(n));
    assert!(render_on_small_stack(
        "700 text groups",
        nested(700),
        Style::Display
    ));
    assert!(!render_on_small_stack(
        "100000 text groups",
        nested(100_000),
        Style::Display
    ));
}

#[test]
fn macros_doubling_in_arguments_are_bounded() {
    // Each macro is two of the next in a fraction's arguments, each parsed
    // apart: 2^18 expansions from a few hundred bytes. The bound on macro
    // expansions is the formula's, not each argument's: an error, at once.
    let names: Vec<String> = (0..=18)
        .map(|i| format!("m{}", char::from(b'a' + i)))
        .collect();
    let mut latex = String::new();
    for pair in names.windows(2) {
        latex.push_str(&format!(
            r"\def\{}{{\frac{{\{}}}{{\{}}}}}",
            pair[0], pair[1], pair[1]
        ));
    }
    latex.push_str(&format!(r"\def\{}{{x}}\{}", names[18], names[0]));
    let start = Instant::now();
    assert!(!render_on_small_stack(
        "doubling macros",
        latex,
        Style::Display
    ));
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn mhchem_stays_bounded() {
    // mhchemParser's machines recurse into `\ce` in `\ce`, and its TeX
    // writes a nuclide's superscript twice: nested superscripts would
    // double the TeX at each level. Deep, long and unbalanced inputs
    // render or are an error, in time, on a small stack.
    let ce = |body: String| format!(r"\require{{mhchem}}\ce{{{body}}}");
    let pu = |body: String| format!(r"\require{{mhchem}}\pu{{{body}}}");
    // Doubling: an error past maxBuffer (and 256 times the input), at once.
    let doubling = ce(nested(r"^{\ce{", r"}}Y", 40));
    let start = Instant::now();
    assert!(!render_on_small_stack(
        "doubling \\ce",
        doubling,
        Style::Display
    ));
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    assert!(render_on_small_stack(
        "a few doublings",
        ce(nested(r"^{\ce{", r"}}Y", 4)),
        Style::Display
    ));
    // \pu's fractions (found by fuzzing): mhchemParser writes each four
    // times, in a \mathchoice, with the fractions before it in its
    // numerator, and an inner \pu in each copy, so twenty fractions, or a
    // few nested \pu's, were exponentially long TeX (56 bytes took half a
    // minute). Each is written once (\mhchemtextchoice): they render, in
    // time, and hundreds are an error for nesting too deep.
    let fractions = |n| pu(nested("a//\\pu{", "}//b", n));
    for (name, latex, renders) in [
        ("3 nested \\pu fractions", fractions(3), true),
        ("12 nested \\pu fractions", fractions(12), true),
        (
            "20 \\pu fractions",
            pu(format!("{}b", "a//".repeat(20))),
            true,
        ),
        (
            "300 \\pu fractions",
            pu(format!("{}b", "a//".repeat(300))),
            false,
        ),
    ] {
        let start = Instant::now();
        assert_eq!(
            render_on_small_stack(name, latex, Style::Display),
            renders,
            "{name}"
        );
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{name}: {:?}",
            start.elapsed()
        );
    }
    // A \ce writes a superscript twice, so a \pu in it is made into TeX
    // twice, and one nested in that four times: a bound for each call
    // alone let them double. The TeX of all of a formula's \ce and \pu is
    // bounded together: an error, at once; a few levels still render.
    let alternating = |n| format!(r"\require{{mhchem}}{}", nested(r"\ce{^{\pu{", "}}Y}", n));
    let start = Instant::now();
    assert!(!render_on_small_stack(
        "\\pu in \\ce superscripts",
        alternating(30),
        Style::Display
    ));
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    assert!(render_on_small_stack(
        "a few \\pu in \\ce superscripts",
        alternating(3),
        Style::Display
    ));
    // MathJax's replacements in mhchem's TeX (found by fuzzing):
    // `\overset{(.*?)}{\long(.*?)}` read to the end of the TeX from each
    // `\overset{`, so TeX with many and no `}{\long` took time quadratic
    // in its length (4 s for 68 KB).
    let start = Instant::now();
    assert!(render_on_small_stack(
        "many \\overset in \\ce",
        ce(r"\overset{a}{b} + ".repeat(2000)),
        Style::Display
    ));
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    // Deep: \ce in \ce, parentheses, braces, to and past the parser's bound.
    for n in [100, 700, 5000] {
        for (open, close) in [(r"\ce{", "}"), ("(", ")"), ("{", "}"), ("_{", "}")] {
            render_on_small_stack(
                &format!("{n} {open}"),
                ce(nested(open, close, n)),
                Style::Display,
            );
        }
    }
    // Long: a reaction of hundreds of parts, a long number, and dollar
    // signs whose groups never close (each scanned to the end).
    assert!(render_on_small_stack(
        "long reaction",
        ce("2 H2O + CO2 <=>[cat.] H2CO3 -> ".repeat(300)),
        Style::Display
    ));
    assert!(render_on_small_stack(
        "long number",
        pu(format!("{} kJ", "1".repeat(3000))),
        Style::Display
    ));
    render_on_small_stack("open dollars", ce(r"$\{".repeat(3000)), Style::Display);
}

#[test]
fn proof_trees_stay_bounded() {
    // An inference nests its premises: a chain of them nests as deep as it
    // is long, to the parser's bound and an error past it; a wide tree and
    // material around it render, in time, on a small stack.
    let tree =
        |body: String| format!(r"\require{{bussproofs}}\begin{{prooftree}}{body}\end{{prooftree}}");
    let chain = |n: usize| tree(format!(r"\AxiomC{{A}}{}", r"\UnaryInfC{B}".repeat(n)));
    assert!(render_on_small_stack(
        "700 inferences",
        chain(700),
        Style::Display
    ));
    assert!(!render_on_small_stack(
        "5000 inferences",
        chain(5000),
        Style::Display
    ));
    // A binary tree of 2^12 axioms.
    let mut body = String::from(r"\AxiomC{A}");
    for _ in 0..12 {
        body = format!(r"{body}{body}\BinaryInfC{{B}}");
    }
    assert!(render_on_small_stack(
        "4096 axioms",
        tree(body),
        Style::Display
    ));
    // Axioms never inferred from, and groups that are not the proof's.
    assert!(render_on_small_stack(
        "5000 axioms",
        tree(r"\AxiomC{A}".repeat(5000)),
        Style::Display
    ));
    assert!(!render_on_small_stack(
        "5000 groups in a tree",
        tree(nested("{", "}", 5000)),
        Style::Display
    ));
    assert!(render_on_small_stack(
        "groups in a tree",
        tree(format!(r"\AxiomC{{A}}{}", nested("{", "}", 300))),
        Style::Display
    ));
    // A proof in an axiom, a conclusion or a label nests as deep as its
    // own inferences under the enclosing ones: 40 wrappings of 400
    // inferences (16000 deep) are past the bound, not a deeper AST.
    let bare = |body: String| format!(r"\begin{{prooftree}}{body}\end{{prooftree}}");
    for (name, wrap) in [
        ("proofs in axioms", r"\AxiomC{$X$}"),
        ("proofs in conclusions", r"\AxiomC{A}\UnaryInfC{$X$}"),
        (
            "proofs in labels",
            r"\AxiomC{A}\LeftLabel{$X$}\UnaryInfC{B}",
        ),
    ] {
        let mut inner = String::from("A");
        for _ in 0..40 {
            let body = format!(
                "{}{}",
                wrap.replace('X', &inner),
                r"\UnaryInfC{B}".repeat(400)
            );
            inner = bare(body);
        }
        assert!(
            !render_on_small_stack(
                name,
                format!(r"\require{{bussproofs}}{inner}"),
                Style::Display
            ),
            "{name}"
        );
    }
}

#[test]
fn huge_dimensions_are_tex_s_largest() {
    // A dimension of a hundred digits (found by fuzzing) was infinite in
    // the display list. TeX takes none past \maxdimen (16383.99999pt,
    // "Dimension too large") and goes on with it; so does formula-core.
    let big = "9".repeat(100);
    let max_dimen = 1638.4;
    for latex in [
        format!(r"\Rule{{2cm}}{{{big}cm}}{{1cm}}"),
        format!(r"\rule{{{big}pt}}{{{big}in}}"),
        format!(r"x\kern{big}em y\kern-{big}mu z"),
        format!(r"\hspace{{{big}cm}}\mspace{{{big}mu}}x"),
        format!(r"\raise{big}pt\hbox{{x}}\lower{big}pt\hbox{{y}}"),
        format!(r"\xmathstrut[{big}]{{{big}}}x"),
        format!(r"\bbox[{big}pt]{{x}}"),
        format!(r"\enclose{{box}}[data-padding={big}em,data-thickness={big}]{{x}}"),
        format!(r"\cancelto{{{big}}}{{x}}"),
        format!(r"\begin{{array}}{{c}}x\\[{big}pt]y\end{{array}}"),
        format!(r"\genfrac{{(}}{{)}}{{{big}pt}}{{0}}{{x}}{{y}}"),
    ] {
        let snap = render_latex(&latex, &bundled_font(), &RenderOptions::default())
            .unwrap_or_else(|e| panic!("{latex}: {e}"));
        let b = snap.bounds();
        for (what, v) in [
            ("width", formula_core::em_to_f32(b.width)),
            ("ascent", formula_core::em_to_f32(b.ascent)),
            ("descent", formula_core::em_to_f32(b.descent)),
            ("ink_left", formula_core::em_to_f32(snap.ink_start())),
            ("ink_right", formula_core::em_to_f32(snap.ink_end())),
        ] {
            assert!(
                v.is_finite() && v.abs() < 20.0 * max_dimen,
                "{latex}: {what} {v}"
            );
        }
    }
}

#[test]
fn an_expansion_at_the_end_of_a_cell_renders_or_is_an_error() {
    // Found by fuzzing: `\ce` read its argument past the end of the
    // cell's text, and its TeX went in front of a position past the end.
    let latex = "\\begin{eqnarray}a&=&b\\\\\0\0\0\u{10}\0\0\\ce\\".to_string();
    render_on_small_stack("ce at the end of a cell", latex, Style::Display);
}

#[test]
fn an_error_in_an_environments_end_code_is_where_the_environment_ends() {
    // The end code is parsed apart from the rest of the formula; its error
    // is at the `\end` that brought it in, as before it was parsed apart.
    for rest in ["+y+z", ""] {
        let latex = format!(r"\newenvironment{{foo}}{{}}{{\frac}}\begin{{foo}}x\end{{foo}}{rest}");
        let err = render_latex(&latex, &bundled_font(), &RenderOptions::default()).unwrap_err();
        let end = latex.len() - rest.len();
        assert!(
            matches!(err, formula_core::Error::Parse { offset, .. } if offset == end),
            "{latex}: {err:?}"
        );
    }
}
