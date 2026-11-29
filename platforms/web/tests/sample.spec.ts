import { expect, test, type Page } from "@playwright/test";

async function open(page: Page): Promise<void> {
    await page.goto("/samples/web/");
    await page.waitForFunction(() => document.documentElement.dataset.ready === "true");
}

// Geometry, exact: every formula's baseline is its line's text baseline,
// its boxes are the core's metrics times the font size, and lines wrap only
// between pieces.
test("formulas sit on the text baseline with the core's metrics", async ({ page }) => {
    await open(page);
    const report = await page.evaluate(async () => {
        const { Renderer } = await import("formula-core");
        // The labels the page's displays define, as the host passes them on.
        const math = new Renderer({ labels: { gauss: "1", square: "2" } });
        const problems: string[] = [];
        let boxes = 0;
        for (const formula of Array.from(document.querySelectorAll<HTMLElement>("#document p .fc-math"))) {
            const size = parseFloat(getComputedStyle(formula).fontSize);
            const latex = formula.querySelector(".fc-source")!.textContent!.slice(1, -1);
            // An empty inline-block's bottom edge is its line's baseline.
            const probe = document.createElement("span");
            probe.style.cssText = "display:inline-block;width:0;height:0";
            formula.before(probe);
            const text = probe.getBoundingClientRect().bottom;
            probe.remove();
            const shown = Array.from(formula.querySelectorAll<HTMLElement>(":scope > .fc-run > .fc-box"));
            let pieces;
            try {
                pieces = math.pieces(latex);
            } catch {
                continue; // the error formula: one recovered box
            }
            if (pieces.length !== shown.length) problems.push(`${latex}: ${shown.length} boxes`);
            const baseline = (i: number): number =>
                shown[i].getBoundingClientRect().bottom - pieces[i].formula.descent * size;
            shown.forEach((box, i) => {
                boxes++;
                const f = pieces[i].formula;
                const r = box.getBoundingClientRect();
                if (Math.abs(r.width - f.width * size) > 0.02) problems.push(`${latex} #${i}: width ${r.width}`);
                if (Math.abs(r.height - (f.ascent + f.descent) * size) > 0.02) {
                    problems.push(`${latex} #${i}: height ${r.height}`);
                }
                // On one line, the gap between boxes is the glue.
                if (i > 0 && Math.abs(baseline(i) - baseline(i - 1)) < 0.5) {
                    const gap = r.left - shown[i - 1].getBoundingClientRect().right;
                    if (Math.abs(gap - pieces[i - 1].glue * size) > 0.05) {
                        problems.push(`${latex} #${i}: gap ${gap} for glue ${pieces[i - 1].glue * size}`);
                    }
                }
                // Boxes of one run (no break between them) share a baseline.
                if (i > 0 && box.parentElement === shown[i - 1].parentElement) {
                    if (Math.abs(baseline(i) - baseline(i - 1)) > 0.5) problems.push(`${latex} #${i}: wrapped inside`);
                }
            });
            if (Math.abs(baseline(0) - text) > 0.5) problems.push(`${latex}: baseline ${baseline(0)} vs ${text}`);
        }
        return { problems, boxes };
    });
    expect(report.problems).toEqual([]);
    expect(report.boxes).toBeGreaterThan(40);
});

test("long formulas wrap, and a \\* shows its × only at a break, within the line", async ({ page }) => {
    await open(page);
    // Each mark: shown, whether the line broke after its box (from the
    // baselines of its box and of what follows the break), and whether it
    // stays within its paragraph.
    const marks = () =>
        page.evaluate(() =>
            Array.from(document.querySelectorAll<HTMLElement>("#document .fc-break")).map((m) => {
                const baseline = (box: Element): number =>
                    box.getBoundingClientRect().bottom +
                    (parseFloat((box as HTMLElement).style.verticalAlign) || 0) *
                        parseFloat(getComputedStyle(box).fontSize);
                let next = m.closest(".fc-run")!.nextElementSibling;
                while (next && !next.matches(".fc-run, .fc-end")) next = next.nextElementSibling;
                const after = next!.matches(".fc-end") ? next! : next!.querySelector(".fc-box")!;
                const broke = baseline(after) > baseline(m.previousElementSibling!) + 1;
                const inside = m.getBoundingClientRect().right <= m.closest("p")!.getBoundingClientRect().right + 0.5;
                return { shown: getComputedStyle(m).visibility === "visible", broke, inside };
            })
        );
    const check = async (): Promise<boolean> =>
        (await marks()).every((m) => m.shown === m.broke && (!m.shown || m.inside));
    const wide = await marks();
    expect(wide.length).toBe(7);
    expect(wide.filter((m) => m.broke).length).toBeGreaterThan(0);
    expect(await check()).toBe(true);
    // The tall piece before a \\* on one line: no ×.
    expect(wide[5]).toMatchObject({ shown: false, broke: false });
    // At every width, narrowing, the × follow the breaks and stay within the text.
    for (let width = 700; width >= 300; width -= 23) {
        await page.setViewportSize({ width, height: 900 });
        await expect.poll(check, { message: `at ${width}px` }).toBe(true);
    }
    // Widening again joins lines that a narrower column broke.
    for (let width = 311; width <= 760; width += 29) {
        await page.setViewportSize({ width, height: 900 });
        await expect.poll(check, { message: `widened to ${width}px` }).toBe(true);
    }
    expect(await marks()).toEqual(wide);
});

test("widening joins a line that a \\* broke", async ({ page }) => {
    await open(page);
    const result = await page.evaluate(async () => {
        const { Renderer, reflow } = await import("formula-core");
        const math = new Renderer();
        const [a, b] = math.pieces("a\\*{bcdef}");
        const div = document.createElement("div");
        div.style.cssText = "font-size:20px;width:1px";
        div.append(math.inline("a\\*{bcdef}"));
        document.body.append(div);
        const mark = div.querySelector<HTMLElement>(".fc-break")!;
        reflow(div);
        const narrow = getComputedStyle(mark).visibility;
        // Room for both pieces on one line, but not for the hidden × too.
        div.style.width = `${(a.formula.width + a.glue + b.formula.width) * 20 + 1}px`;
        reflow(div);
        const shown = div.querySelectorAll(".fc-box");
        const wide = getComputedStyle(mark).visibility;
        const lines = Array.from(shown).map((x) =>
            Math.round(
                x.getBoundingClientRect().bottom + parseFloat((x as HTMLElement).style.verticalAlign || "0") * 20
            )
        );
        div.remove();
        return { narrow, wide, lines };
    });
    expect(result.narrow).toBe("visible");
    expect(result.wide).toBe("hidden");
    expect(new Set(result.lines).size).toBe(1);
});

test("right-to-left text keeps a formula left to right; a final \\\\ breaks the text after it", async ({ page }) => {
    await open(page);
    const result = await page.evaluate(() => {
        const rtl = Array.from(document.querySelectorAll<HTMLElement>("#document p[dir=auto]")).at(-1)!;
        const xs = Array.from(rtl.querySelectorAll(".fc-box")).map((b) => b.getBoundingClientRect().left);
        const math = Array.from(document.querySelectorAll<HTMLElement>("#document .fc-math")).find(
            (m) => m.querySelector(".fc-source")!.textContent === "$z = 3 \\\\$"
        )!;
        const range = document.createRange();
        range.selectNodeContents(math.nextSibling!);
        const box = math.querySelector(".fc-box")!.getBoundingClientRect();
        return { xs, after: range.getClientRects()[0].top, bottom: box.bottom };
    });
    expect(result.xs.length).toBe(3);
    expect(result.xs).toEqual([...result.xs].sort((a, b) => a - b));
    expect(result.after).toBeGreaterThan(result.bottom);
});

test("numbers, references and errors", async ({ page }) => {
    await open(page);
    const links = page.locator("#document a.fc-link");
    await expect(links).toHaveCount(2);
    await expect(links.first()).toHaveAttribute("href", "#eq-gauss");
    // The links are in the accessibility tree, named by what they show.
    await expect(page.getByRole("link", { name: "1", exact: true })).toHaveCount(1);
    await expect(links.first()).toHaveAccessibleName("1");
    await expect(page.locator("#eq-gauss")).toHaveCount(1);
    await expect(page.locator("#eq-square")).toHaveCount(1);
    const math = page.locator("#document .fc-math").first();
    await expect(math).toHaveAttribute("role", "math");
    await expect(math).toHaveAttribute("aria-label", "e^{i\\pi} + 1 = 0");
});

// Pixels, with a tolerance for anti-aliasing: what formula-core draws, and
// where the text put it. The text's own glyphs are hidden
// (tests/screenshot.css): each machine's FreeType settings rasterize them a
// little differently, while the formulas are paths. The right-to-left line
// is masked: its Hebrew comes from whatever font the system has.
for (const scheme of ["light", "dark"] as const) {
    test(`screenshot, ${scheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme: scheme });
        await open(page);
        await expect(page).toHaveScreenshot(`document-${scheme}.png`, {
            fullPage: true,
            stylePath: "tests/screenshot.css",
            mask: [page.locator("#document p[dir=auto]").last()]
        });
    });
}
