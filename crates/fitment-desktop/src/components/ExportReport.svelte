<script>
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import { Download, FileSpreadsheet, X } from "@lucide/svelte";
  let { result } = $props();
  let dialog;
  let format = $state("csv");
  let busy = $state(false);
  let error = $state("");
  let success = $state("");

  async function write() {
    busy = true;
    error = "";
    try {
      const extension = format.toUpperCase();
      const path = await save({
        defaultPath: result.file.replace(/\.xml$/i, "") + "-review." + format,
        filters: [{ name: extension + " report", extensions: [format] }],
      });
      if (!path) return;
      await invoke("export_report", { req: { id: result.id, path, format } });
      success = extension + " saved to " + path.split(/[\\/]/).pop();
      dialog.close();
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  function openExport() {
    success = "";
    format = "csv";
    error = "";
    dialog.showModal();
  }
</script>

<button onclick={openExport}><Download size={16} />Export</button>
{#if success}
  <div class="toast row" role="status">
    {success}
    <button class="icon" aria-label="Dismiss export message" onclick={() => (success = "")}>
      <X size={16} />
    </button>
  </div>
{/if}

<dialog
  bind:this={dialog}
  aria-labelledby="export-title"
  oncancel={(event) => busy && event.preventDefault()}
>
  <div class="between">
    <h2 id="export-title">Export report</h2>
    <button class="icon" disabled={busy} aria-label="Close export" onclick={() => dialog.close()}>
      <X size={18} />
    </button>
  </div>
  <p>
    Includes all issues from <strong>{result.file}</strong> and the coverage of this check. Screen filters
    and earlier results are excluded.
  </p>
  <label>
    <strong>File format</strong>
    <select disabled={busy} bind:value={format}>
      <option value="csv">CSV · For a supplier or spreadsheet</option>
      <option value="json">JSON · Complete report</option>
      <option value="ndjson">NDJSON · One line per issue</option>
      <option value="sarif">SARIF · Code review</option>
    </select>
  </label>
  {#if format === "csv"}
    <div class="notice row">
      <FileSpreadsheet size={20} />Includes part numbers and suggested fixes. Local paths and raw XML
      stay private.
    </div>
  {:else}
    <p class="notice warn">
      Technical reports can include local paths and diagnostic messages. Review the file before sharing.
    </p>
    {#if format === "ndjson"}<p>
        With zero issues this file will be empty. Use JSON to preserve coverage.
      </p>{/if}
  {/if}
  {#if error}<p role="alert" class="notice danger">{error}</p>{/if}
  <div class="row end">
    <button disabled={busy} onclick={() => dialog.close()}>Cancel</button>
    <button disabled={busy} class="primary" onclick={write}>
      <Download size={16} />{busy ? "Saving…" : "Save " + format.toUpperCase()}
    </button>
  </div>
</dialog>

<style>
  select {
    margin-top: 6px;
  }
  .end {
    justify-content: end;
    margin-top: 20px;
  }
  .toast {
    position: fixed;
    right: 24px;
    bottom: 22px;
    z-index: 2;
    background: white;
    color: var(--green);
    padding: 6px 8px 6px 16px;
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: 0 6px 24px #19223a19;
    max-width: 70vw;
    overflow-wrap: anywhere;
    font-size: 13px;
  }
</style>
