<script>
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "@tauri-apps/plugin-dialog";

  let oldFile = $state("");
  let newFile = $state("");
  let result = $state(null);
  let parsed = $state(null);
  let running = $state(false);
  let error = $state("");

  async function pick(which) {
    const path = await open({
      multiple: false,
      filters: [{ name: "ACES XML", extensions: ["xml"] }],
    });
    if (!path) return;
    if (which === "old") oldFile = path;
    else newFile = path;
  }

  async function runDiff() {
    if (!oldFile || !newFile) {
      error = "Select old and new ACES files.";
      return;
    }
    running = true;
    error = "";
    try {
      result = await invoke("run_diff", { req: { old: oldFile, new: newFile } });
      parsed = JSON.parse(result);
    } catch (e) {
      error = String(e);
      parsed = null;
    } finally {
      running = false;
    }
  }

  async function exportJson() {
    if (!result) return;
    const path = await save({
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (path) {
      await invoke("save_diff_json", { path });
    }
  }
</script>

<section class="panel">
  <h2>Diff two ACES files</h2>
  <label>
    <span>Old file</span>
    <div class="row">
      <input bind:value={oldFile} />
      <button type="button" onclick={() => pick("old")}>Browse…</button>
    </div>
  </label>
  <label>
    <span>New file</span>
    <div class="row">
      <input bind:value={newFile} />
      <button type="button" onclick={() => pick("new")}>Browse…</button>
    </div>
  </label>
  <button class="primary" onclick={runDiff} disabled={running}>
    {running ? "Diffing…" : "Run diff"}
  </button>
  {#if error}
    <p class="error">{error}</p>
  {/if}
</section>

{#if parsed}
  <section class="panel">
    <h2>Results</h2>
    <div class="counts row">
      <span>Added: {parsed.added?.length ?? 0}</span>
      <span>Removed: {parsed.removed?.length ?? 0}</span>
      <span>Modified: {parsed.modified?.length ?? 0}</span>
    </div>
    <button type="button" onclick={exportJson}>Save diff JSON</button>
  </section>

  {#if parsed.added?.length}
    <section class="panel">
      <h3>Added ({parsed.added.length})</h3>
      <pre>{JSON.stringify(parsed.added.slice(0, 50), null, 2)}{parsed.added.length > 50 ? "\n…" : ""}</pre>
    </section>
  {/if}

  {#if parsed.removed?.length}
    <section class="panel">
      <h3>Removed ({parsed.removed.length})</h3>
      <pre>{JSON.stringify(parsed.removed.slice(0, 50), null, 2)}{parsed.removed.length > 50 ? "\n…" : ""}</pre>
    </section>
  {/if}

  {#if parsed.modified?.length}
    <section class="panel">
      <h3>Modified ({parsed.modified.length})</h3>
      <pre>{JSON.stringify(parsed.modified.slice(0, 20), null, 2)}{parsed.modified.length > 20 ? "\n…" : ""}</pre>
    </section>
  {/if}
{/if}

<style>
  .counts {
    gap: 1rem;
    margin-bottom: 0.75rem;
  }
  pre {
    font-size: 0.75rem;
    max-height: 200px;
    overflow: auto;
    margin: 0;
  }
  h3 {
    margin: 0 0 0.5rem;
    font-size: 0.875rem;
  }
</style>
