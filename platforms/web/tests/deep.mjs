// The deepest formulas the parser takes render, and one level deeper is
// formula-core's error (or a formula, where the nesting is not the
// parser's), not the engine's, on a small stack: run with
// `node --stack-size=<KiB> tests/deep.mjs` after ./build.sh. WebAssembly's
// stack is the engine's and cannot grow (a browser's is about 1 MiB, less
// in a worker or on a phone), so parsing and layout must not go a call
// deeper on it per level of nesting (the core's `stack`). A stack overflow
// is a RangeError and may leave the module unusable, so the first one ends
// the run.
import { readFileSync } from "node:fs";
import { Renderer, Session, init } from "../dist/index.js";

await init(readFileSync(new URL("../pkg/formula_core_wasm_bg.wasm", import.meta.url)));
const math = new Renderer({ packages: ["bussproofs", "html"] });
const nested = (open, close, n) => `${open.repeat(n)}x${close.repeat(n)}`;
const cases = {
    groups: (n) => nested("{", "}", n),
    scripts: (n) => nested("x_{", "}", n),
    fractions: (n) => nested("\\frac{", "}{y}", n),
    cfrac: (n) => nested("\\cfrac{a}{", "}", n),
    radicals: (n) => nested("\\sqrt{", "}", n),
    enclose: (n) => nested("\\enclose{radical}{", "}", n),
    matrices: (n) => nested("\\begin{matrix}", "\\end{matrix}", n),
    cases: (n) => nested("\\begin{cases}", "&a\\end{cases}", n),
    aligned: (n) => nested("\\begin{aligned}", "&=a\\end{aligned}", n),
    delimiters: (n) => nested("\\left(", "\\right)", n),
    text: (n) => nested("\\text{a $", "$ b}", n),
    parbox: (n) => nested("\\parbox{4em}{a $", "$}", n),
    colorbox: (n) => nested("\\colorbox{red}{$", "$}", n),
    style: (n) => nested("\\style{color:red}{", "}", n),
    overset: (n) => nested("\\overset{a}{", "}", n),
    overbrace: (n) => nested("\\overbrace{", "}^a", n),
    xarrow: (n) => nested("\\xrightarrow[{", "}]{a}", n),
    choice: (n) => nested("\\mathchoice{a}{b}{c}{", "}", n),
    definition: (n) => "\\def\\a#1{\\frac{#1}{y}}" + nested("\\a{", "}", n),
    chemistry: (n) => "\\ce{" + nested("(", ")", n) + "}",
    "chemistry in chemistry": (n) => nested("\\ce{A^{", "}}", n),
    proof: (n) =>
        "\\begin{prooftree}\\AxiomC{x}" + "\\UnaryInfC{x}".repeat(n) + "\\AxiomC{y}\\BinaryInfC{z}\\end{prooftree}"
};
// What rendering `latex` gives: "ok", "error", or the overflow.
function render(latex, display) {
    try {
        math.formula(latex, display);
        return "ok";
    } catch (e) {
        if (e instanceof RangeError || e instanceof WebAssembly.RuntimeError) return `overflow (${e})`;
        return "error";
    }
}
function fail(message) {
    console.error(message);
    process.exit(1);
}
for (const [name, make] of Object.entries(cases)) {
    for (const display of [false, true]) {
        const where = `${name}, ${display ? "displayed" : "in-line"}`;
        // The deepest that renders, between 1 and 1000 levels.
        let [ok, deep] = [1, 1000];
        while (deep - ok > 1) {
            const n = (ok + deep) >> 1;
            const outcome = render(make(n), display);
            if (outcome === "ok") ok = n;
            else if (outcome === "error") deep = n;
            else fail(`${where}, ${n} levels: ${outcome}`);
        }
        const outcome = render(make(deep), display);
        if (outcome.startsWith("overflow")) fail(`${where}, ${deep} levels: ${outcome}`);
        if (ok < 100) fail(`${where}: only ${ok} levels render`);
    }
}
// Long but shallow: 40,001-atom row and long chemical formula must not overflow either.
for (const [name, latex] of [
    ["a long row", "x+".repeat(20_000) + "x"],
    ["a long chemical formula", "\\ce{" + "H2O + ".repeat(2_000) + "H2O}"]
]) {
    const outcome = render(latex, true);
    if (outcome !== "ok") fail(`${name}: ${outcome}`);
}
// Incremental Session over both deeply nested and 40,001-atom shallow expressions.
{
    const s = Session.source(nested("\\frac{", "}{y}", 120), true);
    if (s.tape().cmdCount < 100) fail("session deep formula: unexpected empty tape");
    s.reset("x+".repeat(20_000) + "x");
    if (s.tape().cmdCount < 40_001) fail("session 40,001-atom formula: unexpected command count");
    s.free();
}
console.log("The deepest formulas render on this stack.");
