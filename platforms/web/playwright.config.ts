import { defineConfig } from "@playwright/test";
import { fileURLToPath } from "node:url";

// The sample page (samples/web) is the integration test: build first
// (./build.sh), then `npx playwright test`. Goldens are refreshed with
// FORMULA_CORE_UPDATE_SNAPSHOTS=1, as the core's SVG snapshots are.
export default defineConfig({
    testDir: "tests",
    snapshotPathTemplate: "{testDir}/golden/{arg}{ext}",
    updateSnapshots: process.env.FORMULA_CORE_UPDATE_SNAPSHOTS ? "all" : "missing",
    use: {
        baseURL: "http://localhost:8123",
        viewport: { width: 760, height: 900 },
        deviceScaleFactor: 1,
        browserName: "chromium",
        // Text rasterized the same on every Linux machine (tests/fonts.conf).
        launchOptions: {
            env: { ...process.env, FONTCONFIG_FILE: fileURLToPath(new URL("tests/fonts.conf", import.meta.url)) }
        },
        trace: "off"
    },
    expect: { toHaveScreenshot: { maxDiffPixelRatio: 0.002, threshold: 0.2 } },
    webServer: {
        command: "node ../../samples/web/serve.mjs",
        env: { PORT: "8123" },
        url: "http://localhost:8123/samples/web/",
        reuseExistingServer: !process.env.CI
    }
});
