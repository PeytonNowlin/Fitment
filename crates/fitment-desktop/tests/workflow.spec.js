import { expect, test } from "@playwright/test";
import { readFile, mkdir } from "node:fs/promises";
import { resolve, sep } from "node:path";

const dist = resolve("dist");

async function launch(page) {
  // Exercise the exact production bundle without depending on a dev server.
  await page.route("**/*", async (route) => {
    const url = new URL(route.request().url());
    if (url.origin !== "http://localhost") return route.abort();
    const path = resolve(dist, url.pathname === "/" ? "index.html" : url.pathname.slice(1));
    if (!path.startsWith(dist + sep)) return route.abort();
    await route.fulfill({ path });
  });
  await page.addInitScript(() => {
    window.calls = [];
    window.callbacks = {};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
      transformCallback: (handler) => handler,
      async invoke(command, payload = {}) {
        if (command === "plugin:event|listen") {
          window.callbacks[payload.event] = payload.handler;
          return 1;
        }
        if (command === "plugin:event|unlisten") return;
        window.calls.push(command);
        if (command === "get_settings")
          return { severity: "warning", refdb_path: "", threads: null, suppress_path: null };
        if (window.handlers?.[command]) return window.handlers[command](payload);
        throw new Error("Unexpected call " + command);
      },
    };
  });
  await page.goto("http://localhost/");
}

async function capture(page, name) {
  const directory = process.env.FITMENT_SCREENSHOTS;
  if (!directory) return;
  await mkdir(directory, { recursive: true });
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: resolve(directory, name + ".png"), animations: "disabled" });
}

test("start a local check without setup or a reference database", async ({ page }) => {
  await launch(page);
  await expect(page.getByRole("heading", { name: "Check a catalog" })).toBeVisible();
  await expect(page.getByRole("radio", { name: /Basic/ })).toBeChecked();
  await expect(page.getByRole("button", { name: "Choose XML file" })).toBeInViewport();
  await expect(page.getByRole("button", { name: "Try a sample" })).toBeInViewport();
  expect(await page.evaluate(() => window.calls)).toEqual(["get_settings"]);
  await expect(page.getByText(/Files stay on this device/)).toBeInViewport({ ratio: 1 });
  await capture(page, "check");
  await page.setViewportSize({ width: 800, height: 600 });
  await expect(page.getByRole("button", { name: "Try a sample" })).toBeInViewport();
  expect(await page.evaluate(() => document.body.scrollWidth)).toBeLessThanOrEqual(800);
  await expect(page.getByText(/Files stay on this device/)).toBeInViewport({ ratio: 1 });
  await capture(page, "check-compact");
});

async function sampleBridge(page) {
  const payload = JSON.parse(await readFile(resolve("tests/review.json"), "utf8"));
  await page.evaluate((fixtures) => {
    window.handlers = {
      run_validate({ req }) {
        window.latest = req;
        return { ...fixtures[req.sample].summary, id: req.id };
      },
      get_issues({ id, query }) {
        if (id !== window.latest.id) throw new Error("Stale report");
        const current = fixtures[window.latest.sample];
        if (query.view === "resolved") return current.resolved;
        if (
          (query.severity && query.severity !== "all" && query.severity !== "error") ||
          (query.search &&
            !current.page.items[0]?.share.toLowerCase().includes(query.search.toLowerCase()))
        )
          return fixtures.corrected.page;
        return current.page;
      },
      get_snippet: () => fixtures[window.latest.sample].snippet,
      copy_text({ text }) {
        window.copied = text;
      },
      "plugin:dialog|save": () => "/exports/review.csv",
      export_report({ req }) {
        window.csv = req;
      },
      forget_validation() {
        window.latest = null;
      },
    };
  }, payload);
}

test("review a real sample, share a fix and check the correction", async ({ page }) => {
  await launch(page);
  await sampleBridge(page);
  await page.getByRole("button", { name: "Try a sample" }).click();
  await expect(page.getByRole("heading", { name: "Missing vehicle" })).toBeVisible();
  await expect(page.getByText("BP-205", { exact: true }).first()).toBeVisible();
  await expect(page.getByText(/Vehicle, part and qualifier IDs were not checked/).first()).toBeVisible();
  await expect(page.getByText(/Select the intended vehicle/).first()).toBeInViewport();
  await capture(page, "issue");
  await page.getByRole("button", { name: "Copy issue" }).click();
  const copied = await page.evaluate(() => window.copied);
  expect(copied).toContain("Application 17");
  expect(copied).not.toContain("<App");
  await page.getByText("Technical details", { exact: true }).click();
  await expect(page.locator("pre").first()).toContainText("BP-205");
  await page.getByRole("button", { name: "Export", exact: true }).click();
  await page.getByRole("button", { name: "Save CSV" }).click();
  expect(await page.evaluate(() => window.csv.format)).toBe("csv");
  await page.getByRole("button", { name: "Check corrected sample" }).click();
  await expect(page.getByRole("heading", { name: "No issues found" })).toBeVisible();
  await expect(page.getByRole("button", { name: /1 resolved/i })).toBeVisible();
  await expect(page.getByText(/IDs were not checked/).first()).toBeVisible();
  await capture(page, "corrected");
  await page.getByRole("button", { name: /1 resolved/i }).click();
  await expect(page.getByRole("heading", { name: "Missing vehicle" })).toBeVisible();
  await expect(page.getByText(/From the previous file/)).toBeVisible();
  await page.getByRole("button", { name: "New catalog" }).click();
  await expect(page.getByRole("heading", { name: "Check a catalog" })).toBeVisible();
  await expect(page.getByText("BP-205")).toHaveCount(0);
});

test("a cancelled job cannot replace a new report, and failed checks cannot show a clean report", async ({
  page,
}) => {
  await launch(page);
  await sampleBridge(page);
  await page.evaluate(() => {
    const real = window.handlers.run_validate;
    window.handlers.cancel_validate = () => {};
    window.handlers.run_validate = ({ req }) => {
      window.handlers.run_validate = real;
      return new Promise((resolve) => {
        window.finishLate = () => resolve({ id: req.id, file: "old.xml" });
      });
    };
  });
  await page.getByRole("button", { name: "Try a sample" }).click();
  await page.getByRole("button", { name: "Cancel check" }).click();
  await expect(page.getByText("Check cancelled")).toBeVisible();
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("heading", { name: "Missing vehicle" })).toBeVisible();
  await page.evaluate(() => window.finishLate());
  await expect(page.getByText("old.xml")).toHaveCount(0);
  await page.getByRole("button", { name: "New catalog" }).click();
  await page.evaluate(() => {
    window.handlers.run_validate = () => {
      throw new Error("XML ends unexpectedly at line 27.");
    };
    window.handlers["plugin:dialog|open"] = () => "/test/broken.xml";
  });
  await page.getByRole("button", { name: "Choose XML file" }).click();
  await expect(page.getByRole("alert")).toContainText("XML ends unexpectedly at line 27");
  await expect(page.getByText("No issues found")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Export" })).toHaveCount(0);
});

test("keep valid downloads and require a complete, unambiguous set before activation", async ({
  page,
}) => {
  await launch(page);
  await page.evaluate(() => {
    window.selections = [
      ["vehicles.zip", "other-vehicles.zip", "parts.zip", "broken.zip"],
      ["qualifiers.zip"],
    ];
    const data = [
      { kind: "vcdb", release: "2026-01-29", rows: 4 },
      { kind: "pcdb", release: "2026-01-29", rows: 3 },
      { kind: "qdb", release: null, rows: 2 },
    ];
    window.handlers = {
      "plugin:dialog|open": () => window.selections.shift(),
      inspect_reference({ path }) {
        if (path === "broken.zip") throw new Error("Unreadable ZIP file.");
        const kind = path.includes("vehicles") ? "vcdb" : path.includes("parts") ? "pcdb" : "qdb";
        return { kind, name: path, release: data.find((d) => d.kind === kind).release };
      },
      install_references({ inputs, retain }) {
        window.activation = { inputs, retain };
        return { settings: { refdb_path: "local.duckdb", severity: "all" }, datasets: data };
      },
      reference_status: () => data,
      preview_references: () =>
        data.map((d) => ({
          ...d,
          label: d.kind,
          catalog: "2026-01-31",
          status: d.release ? "mismatch" : "unknown",
        })),
    };
  });
  await page.getByRole("radio", { name: /Enhanced/ }).check();
  await page.getByRole("button", { name: "Set up Enhanced" }).click();
  const submit = page.getByRole("button", { name: "Import and use Enhanced" });
  await expect(submit).toBeDisabled();
  await capture(page, "reference-empty");
  await page.getByRole("button", { name: "Choose ZIP files" }).click();
  await expect(page.getByText("2 of 3 ready", { exact: true })).toBeVisible();
  await expect(page.getByText(/Unreadable ZIP/)).toBeVisible();
  await expect(page.getByText(/already selected/)).toBeVisible();
  await expect(submit).toBeDisabled();
  await page.getByRole("button", { name: "Remove broken.zip" }).click();
  await page.getByRole("button", { name: "Choose ZIP files" }).click();
  await expect(page.getByText("3 of 3 ready", { exact: true })).toBeVisible();
  await expect(submit).toBeDisabled();
  await page.getByRole("button", { name: "Remove other-vehicles.zip" }).click();
  await expect(submit).toBeEnabled();
  await capture(page, "references");
  await submit.click();
  await expect(page.getByRole("radio", { name: /Enhanced/ })).toBeChecked();
  expect(await page.evaluate(() => window.activation)).toEqual({
    inputs: ["vehicles.zip", "parts.zip", "qualifiers.zip"],
    retain: false,
  });
  await page.evaluate(() => window.selections.push("/incoming/catalog.xml"));
  await page.getByRole("button", { name: "Choose XML file" }).click();
  await expect(page.getByRole("heading", { name: "Review reference dates" })).toBeVisible();
  await expect(page.getByText("Different").first()).toBeVisible();
  await expect(page.getByText("Unknown").first()).toBeVisible();
  expect(await page.evaluate(() => window.calls.includes("run_validate"))).toBe(false);
  await page.evaluate(() => {
    window.handlers.run_validate = ({ req }) => {
      window.submitted = req;
      throw new Error("The saved reference set is missing.");
    };
  });
  await page.getByRole("button", { name: "Run Enhanced" }).click();
  await expect(page.getByText(/saved reference set is missing/)).toBeVisible();
  expect(await page.evaluate(() => window.submitted.dates)).toHaveLength(3);
  expect(await page.evaluate(() => window.submitted.mode)).toBe("enhanced");
  await page.getByRole("button", { name: "Run Basic instead" }).click();
  await expect.poll(() => page.evaluate(() => window.submitted.mode)).toBe("basic");
});

test("compare applications, browse changed fields and drop stale comparisons", async ({ page }) => {
  await launch(page);
  await page.evaluate(() => {
    window.files = ["/drop/previous.xml", "/drop/current.xml", "/drop/third.xml"];
    window.handlers = {
      "plugin:dialog|open": () => window.files.shift(),
      run_diff: () => ({ added: 0, removed: 0, modified: 1 }),
      diff_page: () => ({
        matched: 1,
        items: [{ part: "BP-204", app_id: "16", base_vehicle_id: 1001, changed_fields: ["Quantity"] }],
      }),
      forget_diff: () => {},
    };
  });
  await page.getByRole("button", { name: "Compare", exact: true }).click();
  const compare = page.getByRole("button", { name: "Compare files" });
  await expect(compare).toBeDisabled();
  await page.getByRole("button", { name: "Choose previous file" }).click();
  await page.getByRole("button", { name: "Choose current file" }).click();
  await compare.click();
  await expect(page.getByRole("cell", { name: "BP-204" })).toBeVisible();
  await expect(page.getByRole("cell", { name: "Quantity" })).toBeVisible();
  await capture(page, "compare");
  await page.getByRole("button", { name: "Choose current file" }).click();
  await expect(page.getByRole("cell", { name: "BP-204" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Export JSON" })).toHaveCount(0);
});

test("keep unsaved exclusions and make Save As cancellation a no-op", async ({ page }) => {
  await launch(page);
  await page.evaluate(() => {
    window.handlers = {
      "plugin:dialog|open": () => "/reviews/rules.fitment-ignore",
      "plugin:dialog|save": () => null,
      load_suppressions: () => "FIT002:app_id=7",
      save_suppressions: ({ content }) => {
        window.saved = content;
      },
      save_settings: ({ settings }) => {
        window.savedSettings = settings;
      },
    };
  });
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Edit exclusions" }).click();
  await page.getByRole("button", { name: "Open file" }).click();
  const editor = page.getByRole("textbox", { name: "Exclusion rules" });
  await expect(editor).toHaveValue("FIT002:app_id=7");
  await editor.fill("FIT003:app_id=23");
  await page.getByRole("button", { name: "Save as…" }).click();
  expect(await page.evaluate(() => window.saved)).toBeUndefined();
  await page.getByRole("button", { name: "Check catalog", exact: true }).click();
  await expect(page.getByRole("dialog", { name: /Unsaved/ })).toBeVisible();
  await page.getByRole("button", { name: "Keep editing" }).click();
  await page.getByRole("button", { name: "Save and use" }).click();
  await expect.poll(() => page.evaluate(() => window.saved)).toBe("FIT003:app_id=23");
  await expect
    .poll(() => page.evaluate(() => window.savedSettings?.suppress_path))
    .toBe("/reviews/rules.fitment-ignore");
});

test("drag a catalog onto the app and keep warning totals while filtering results", async ({ page }) => {
  await launch(page);
  await sampleBridge(page);
  await page.evaluate(() => {
    const original = window.handlers.run_validate;
    window.handlers.run_validate = ({ req }) => {
      const result = original({ req: { ...req, sample: "original" } });
      window.dropped = req.file;
      return { ...result, file: req.file.split("/").pop(), warnings: 3 };
    };
    window.callbacks["tauri://drag-drop"]({
      payload: { paths: ["/incoming/parts.xml"], position: { x: 200, y: 200 } },
    });
  });
  await expect(page.getByRole("heading", { name: "parts.xml" })).toBeVisible();
  expect(await page.evaluate(() => window.dropped)).toBe("/incoming/parts.xml");
  await page.getByRole("searchbox", { name: "Search issues" }).fill("no results");
  await expect(page.getByText("No matching issues")).toBeVisible();
  await expect(page.getByText("3 warnings")).toBeVisible();
  await page.getByRole("button", { name: "Clear filters" }).click();
  await expect(page.getByRole("heading", { name: "Missing vehicle" })).toBeVisible();
  await page.getByRole("button", { name: "What was checked?" }).click();
  await expect(page.getByRole("dialog").getByText("Skipped")).toHaveCount(4);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("a failed replacement keeps the connected data and disconnect only forgets the path", async ({
  page,
}) => {
  await launch(page);
  await page.evaluate(() => {
    const datasets = ["vcdb", "pcdb", "qdb"].map((kind) => ({ kind, rows: 7, release: null }));
    window.handlers = {
      "plugin:dialog|open": () => "/references/working.duckdb",
      connect_references: () => ({
        datasets,
        settings: { refdb_path: "/references/working.duckdb", severity: "all" },
      }),
      inspect_reference: () => ({ kind: "qdb", name: "qualifiers.zip", release: null }),
      install_references: (request) => {
        window.installAttempt = request;
        throw new Error("Bad qualifier rows.");
      },
      save_settings: ({ settings }) => {
        window.settings = settings;
      },
    };
  });
  await page.getByRole("button", { name: "Reference data" }).click();
  await page.getByRole("button", { name: "Connect existing database" }).click();
  await expect(page.getByText("Connected", { exact: true })).toBeVisible();
  await page.evaluate(() =>
    window.callbacks["tauri://drag-drop"]({
      payload: { paths: ["/new/qualifiers.zip"], position: { x: 200, y: 160 } },
    }),
  );
  await expect(page.getByText(/reuse the rows marked Saved/)).toBeVisible();
  await page.getByRole("button", { name: "Import and use Enhanced" }).click();
  await expect(page.getByText(/previously saved set is unchanged/)).toBeVisible();
  expect(await page.evaluate(() => window.installAttempt)).toEqual({
    inputs: ["/new/qualifiers.zip"],
    retain: true,
  });
  await page.getByRole("button", { name: "Undo selection for Qualifiers (Qdb)" }).click();
  await expect(page.getByText("Connected", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Disconnect", exact: true }).click();
  await page.getByRole("button", { name: "Disconnect set" }).click();
  await expect(page.getByText("0 of 3 ready", { exact: true })).toBeVisible();
  expect(await page.evaluate(() => window.settings.refdb_path)).toBe("");
});

test("key screens meet automated WCAG A and AA checks at minimum window size", async ({ page }) => {
  test.setTimeout(60_000);
  const { default: AxeBuilder } = await import("@axe-core/playwright");
  await page.setViewportSize({ width: 800, height: 600 });
  await launch(page);
  await sampleBridge(page);
  async function audit(name) {
    const results = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze();
    expect
      .soft(
        results.violations.map(({ id, nodes }) => ({
          id,
          targets: nodes.map((n) => n.target),
          detail: nodes[0].failureSummary,
        })),
        name,
      )
      .toEqual([]);
    expect.soft(await page.evaluate(() => document.body.scrollWidth), name).toBeLessThanOrEqual(800);
    await capture(page, name + "-compact");
  }
  await expect(page.getByRole("button", { name: "Try a sample" })).toBeVisible();
  await audit("check");
  await page.getByRole("button", { name: "Try a sample" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Missing vehicle" })).toBeVisible();
  await expect(page.getByText(/Select the intended vehicle/).first()).toBeInViewport();
  await audit("issue");
  await page.getByRole("button", { name: "Check corrected sample" }).click();
  await expect(page.getByRole("heading", { name: "No issues found" })).toBeVisible();
  await audit("corrected");
  await page.getByRole("button", { name: "Reference data" }).click();
  await expect(page.getByRole("button", { name: "Choose ZIP files" })).toBeVisible();
  await audit("references");
  await page.getByRole("button", { name: "Compare", exact: true }).click();
  await audit("compare");
  await page.getByRole("button", { name: "Settings" }).click();
  await audit("settings");
});
