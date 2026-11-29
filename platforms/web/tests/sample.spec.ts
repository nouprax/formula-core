import { expect, test, type Page } from "@playwright/test";

async function open(page: Page): Promise<void> {
    await page.goto("/samples/web/");
    await page.waitForFunction(() => document.documentElement.dataset.ready === "true");
}

// Geometry, exact: every formula's baseline is its line's text baseline,
// its boxes are the core's metrics times the font size, and lines wrap only
// between segments.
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
            const shown = Array.from(formula.querySelectorAll<HTMLElement>(":scope > .fc-group > .fc-box"));
            let segments;
            try {
                segments = math.segments(latex);
            } catch {
                continue; // the error formula: one recovered box
            }
            if (segments.length !== shown.length) problems.push(`${latex}: ${shown.length} boxes`);
            const baseline = (i: number): number =>
                shown[i].getBoundingClientRect().bottom - segments[i].formula.descent * size;
            shown.forEach((box, i) => {
                boxes++;
                const f = segments[i].formula;
                const r = box.getBoundingClientRect();
                if (Math.abs(r.width - f.width * size) > 0.02) problems.push(`${latex} #${i}: width ${r.width}`);
                if (Math.abs(r.height - (f.ascent + f.descent) * size) > 0.02) {
                    problems.push(`${latex} #${i}: height ${r.height}`);
                }
                // Boxes of one group (no break between them) share a baseline.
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

test("long formulas wrap, and a \\* shows its × only at a break", async ({ page }) => {
    await open(page);
    const marks = await page.evaluate(() =>
        Array.from(document.querySelectorAll<HTMLElement>("#document .fc-break")).map((m) => {
            const next = m.closest(".fc-group")!.nextElementSibling!;
            const broke = next.getBoundingClientRect().top > m.parentElement!.getBoundingClientRect().top + 1;
            return { shown: getComputedStyle(m).display !== "none", broke };
        })
    );
    expect(marks.length).toBe(5);
    expect(marks.filter((m) => m.broke).length).toBeGreaterThan(0);
    for (const m of marks) expect(m.shown).toBe(m.broke);
    // Narrower, the breaks move and the × follow them.
    await page.setViewportSize({ width: 420, height: 900 });
    await page.waitForFunction(() => {
        const ms = Array.from(document.querySelectorAll<HTMLElement>("#document .fc-break"));
        return ms.every((m) => {
            const next = m.closest(".fc-group")!.nextElementSibling!;
            const broke = next.getBoundingClientRect().top > m.parentElement!.getBoundingClientRect().top + 1;
            return (getComputedStyle(m).display !== "none") === broke;
        });
    });
});

test("numbers, references and errors", async ({ page }) => {
    await open(page);
    const links = page.locator("#document a.fc-link");
    await expect(links).toHaveCount(2);
    await expect(links.first()).toHaveAttribute("href", "#eq-gauss");
    await expect(page.locator("#eq-gauss")).toHaveCount(1);
    await expect(page.locator("#eq-square")).toHaveCount(1);
    const math = page.locator("#document .fc-math").first();
    await expect(math).toHaveAttribute("role", "math");
    await expect(math).toHaveAttribute("aria-label", "e^{i\\pi} + 1 = 0");
});

// Pixels, with a tolerance for anti-aliasing. The right-to-left line is
// masked: its Hebrew comes from whatever font the system has.
for (const scheme of ["light", "dark"] as const) {
    test(`screenshot, ${scheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme: scheme });
        await open(page);
        await expect(page).toHaveScreenshot(`document-${scheme}.png`, {
            fullPage: true,
            mask: [page.locator("#document p[dir=auto]").last()]
        });
    });
}
