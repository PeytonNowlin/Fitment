async function verifyDesktop(files) {
  const invoke = (command, args = {}) => window.__TAURI_INTERNALS__.invoke(command, args);
  const expect = (ok, description) => {
    if (!ok) throw new Error(description);
  };
  const waitFor = (selector, label) =>
    new Promise((resolve, reject) => {
      const find = () =>
        Array.from(document.querySelectorAll(selector)).find(
          (node) => !node.closest("[hidden]") && node.textContent.trim().replace(/\s+/g, " ") === label,
        );
      const observer = new MutationObserver(check);
      const timer = setTimeout(() => {
        observer.disconnect();
        reject(
          new Error(
            "Did not find " + label + ". " + document.querySelector("[role=alert]")?.textContent,
          ),
        );
      }, 8000);
      function check() {
        const node = find();
        if (node) {
          observer.disconnect();
          clearTimeout(timer);
          resolve(node);
        }
      }
      observer.observe(document.body, {
        childList: true,
        subtree: true,
        characterData: true,
        attributes: true,
      });
      check();
    });
  const result = { ok: false };
  const stage = (payload) => invoke("plugin:event|emit", { event: "fitment-smoke-stage", payload });
  try {
    await stage("Opening the sample");
    (await waitFor("button", "Try a sample")).click();
    await waitFor("h2", "Missing vehicle");
    await waitFor("dd", "BP-205");
    expect(document.body.innerText.includes("IDs were not checked"), "Basic coverage missing");
    await stage("Checking the correction");
    (await waitFor("button", "Check corrected sample")).click();
    await waitFor("h2", "No issues found");
    await waitFor("button", "1 resolved");
    result.recheck = true;
    (await waitFor("button", "New catalog")).click();
    await waitFor("h1", "Check a catalog");
    await stage("Reading XML and exporting the report");
    const first = await invoke("run_validate", {
      req: { id: "first", file: files.original, mode: "basic", compare: false },
    });
    expect(first.errors === 1 && first.app_count === 2, "Unexpected issue count");
    const page = await invoke("get_issues", { id: "first", query: {} });
    const issue = page.items[0];
    expect(issue.app_id === "17" && issue.share.includes("Select the intended vehicle"), "Bad handoff");
    const xml = await invoke("get_snippet", { id: "first", index: issue.index, related: false });
    expect(xml.includes("BP-205") && !xml.includes("BP-204"), "Wrong source record");
    await invoke("export_report", { req: { id: "first", format: "csv", path: files.export } });
    result.handoff = true;
    let failed = false;
    try {
      await invoke("run_validate", {
        req: { id: "broken", file: files.broken, mode: "basic", compare: false },
      });
    } catch {
      failed = true;
    }
    expect(failed, "Incomplete XML returned a report");
    result.malformed = true;
    await stage("Verifying the reference set");
    const settings = await invoke("get_settings");
    expect(!settings.refdb_path, "Expected empty test profile");
    const set = await invoke("install_references", { inputs: files.inputs, retain: false });
    expect(set.datasets.length === 3, "Incomplete reference set");
    const dates = await invoke("preview_references", { file: files.corrected });
    const enhanced = await invoke("run_validate", {
      req: { id: "full", file: files.corrected, mode: "enhanced", dates, compare: false },
    });
    expect(
      enhanced.coverage.checked.length === 8 && enhanced.coverage.mode === "enhanced",
      "Incomplete Enhanced coverage",
    );
    result.referenceChecks = enhanced.coverage.checked.length;
    const diff = await invoke("run_diff", { req: { old: files.original, new: files.corrected } });
    expect(diff.added === 1 && diff.removed === 1 && !diff.modified, "Unexpected catalog diff");
    result.compare = true;
    result.ok = true;
  } catch (error) {
    result.error = String(error);
  }
  await invoke("plugin:event|emit", { event: "fitment-smoke-complete", payload: result });
}
