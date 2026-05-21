<script>
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";

  let { settings } = $props();

  let vcdb = $state("");
  let pcdb = $state("");
  let qdb = $state("");
  let log = $state([]);
  let running = $state(false);
  let error = $state("");

  async function pickDir(target) {
    const path = await open({ directory: true, multiple: false });
    if (!path) return;
    if (target === "vcdb") vcdb = path;
    else if (target === "pcdb") pcdb = path;
    else qdb = path;
  }

  async function runImport() {
    if (!vcdb && !pcdb && !qdb) {
      error = "Select at least one ASCII drop folder.";
      return;
    }
    running = true;
    error = "";
    log = ["Starting import…"];
    try {
      await invoke("run_import_refdb", {
        req: {
          refdb: settings.refdb_path,
          vcdb_dir: vcdb || null,
          pcdb_dir: pcdb || null,
          qdb_dir: qdb || null,
        },
      });
      log = [...log, "Import finished successfully."];
    } catch (e) {
      error = String(e);
    } finally {
      running = false;
    }
  }
</script>

<section class="panel">
  <h2>Build / update refdb</h2>
  <p class="hint">
    Point each picker at an AutoCare ASCII drop folder (VCdb, PCdb, Qdb). Imports run sequentially.
  </p>
  <label>
    <span>VCdb folder</span>
    <div class="row">
      <input bind:value={vcdb} placeholder="optional" />
      <button type="button" onclick={() => pickDir("vcdb")}>Browse…</button>
    </div>
  </label>
  <label>
    <span>PCdb folder</span>
    <div class="row">
      <input bind:value={pcdb} placeholder="optional" />
      <button type="button" onclick={() => pickDir("pcdb")}>Browse…</button>
    </div>
  </label>
  <label>
    <span>Qdb folder</span>
    <div class="row">
      <input bind:value={qdb} placeholder="optional" />
      <button type="button" onclick={() => pickDir("qdb")}>Browse…</button>
    </div>
  </label>
  <p class="hint">Target: <code>{settings.refdb_path}</code></p>
  <button class="primary" onclick={runImport} disabled={running}>
    {running ? "Importing…" : "Run import"}
  </button>
  {#if error}
    <p class="error">{error}</p>
  {/if}
</section>

{#if log.length}
  <section class="panel">
    <h2>Log</h2>
    <pre>{log.join("\n")}</pre>
  </section>
{/if}

<style>
  .hint {
    font-size: 0.8125rem;
    color: #8b9cb3;
    margin-bottom: 1rem;
  }
  pre {
    margin: 0;
    font-size: 0.8125rem;
    white-space: pre-wrap;
  }
</style>
