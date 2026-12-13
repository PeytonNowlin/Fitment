<script>
  import { onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import {
    ArrowLeftRight,
    CheckCircle2,
    ChevronLeft,
    ChevronRight,
    Download,
    FileText,
    FolderOpen,
    GitCompareArrows,
  } from "@lucide/svelte";

  let { busy = $bindable(false), dragging } = $props();
  let files = $state(["", ""]);
  let counts = $state(null);
  let kind = $state("modified");
  let total = $derived(counts ? counts.modified + counts.added + counts.removed : 0);
  let page = $state(null);
  let offset = $state(0);
  let search = $state("");
  let error = $state("");
  let message = $state("");
  let running = $state(false);
  let id = 0;
  let timer;
  const types = [
    ["modified", "Modified"],
    ["added", "Added"],
    ["removed", "Removed"],
  ];

  function clear() {
    ++id;
    clearTimeout(timer);
    if (counts) invoke("forget_diff").catch(() => {});
    counts = null;
    page = null;
    search = "";
    error = "";
    message = "";
  }

  onDestroy(clear);

  async function choose(index) {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "ACES catalog", extensions: ["xml"] }],
      });
      if (!path) return;
      clear();
      files[index] = path;
    } catch (e) {
      error = String(e);
    }
  }

  export function drop(paths) {
    clear();
    if (!paths.length || paths.length > 2 || paths.some((path) => !/\.xml$/i.test(path))) {
      error = "Choose one or two ACES XML files.";
      return;
    }
    if (paths.length === 2) files = paths;
    else files[files[0] ? 1 : 0] = paths[0];
  }

  async function compare() {
    clear();
    busy = true;
    running = true;
    try {
      counts = await invoke("run_diff", { req: { old: files[0], new: files[1] } });
      if (total) {
        kind = types.find(([key]) => counts[key])[0];
        await load();
      }
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
      running = false;
    }
  }

  async function load(start = 0) {
    clearTimeout(timer);
    const current = ++id;
    offset = start;
    page = null;
    error = "";
    try {
      const data = await invoke("diff_page", { kind, search, offset });
      if (current === id) page = data;
    } catch (e) {
      if (current === id) error = String(e);
    }
  }

  function filter(event) {
    search = event.currentTarget.value;
    ++id;
    clearTimeout(timer);
    timer = setTimeout(() => load(), 160);
  }

  async function exportJson() {
    busy = true;
    try {
      const path = await save({
        defaultPath: "catalog-changes.json",
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (!path) return;
      await invoke("save_diff_json", { path });
      message = "Saved all changes to " + path.split(/[\\/]/).pop();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="workspace">
  <div class="page-title">
    <h1>Compare catalogs</h1>
    <p>See which applications were added, removed or modified between two exports.</p>
  </div>
  {#if error}<p class="notice danger" role="alert">{error}</p>{/if}
  {#if message}<p class="notice good" role="status">{message}</p>{/if}
  <div class="panel" class:dragging>
    <div class="files">
      {#each ["Previous", "Current"] as label, i}
        {#if i === 1}
          <button
            class="icon"
            title="Swap files"
            aria-label="Swap files"
            disabled={busy || !files.some(Boolean)}
            onclick={() => {
              clear();
              files = [files[1], files[0]];
            }}
          >
            <ArrowLeftRight size={18} />
          </button>
        {/if}
        <button
          class="file"
          disabled={busy}
          title={files[i] || "Choose XML file"}
          onclick={() => choose(i)}
        >
          <span class="symbol">
            {#if files[i]}<FileText size={20} />{:else}<FolderOpen size={20} />{/if}
          </span>
          <span class="grow">
            <strong>Choose {label.toLowerCase()} file</strong>
            <span class="ellipsis">{files[i] ? files[i].split(/[\\/]/).pop() : "ACES XML"}</span>
          </span>
        </button>
      {/each}
    </div>
    <div class="between footer wrap">
      <p class="small">
        {files[0] && files[0] === files[1]
          ? "Choose two different files."
          : "Compares supported fields and ignores XML formatting."}
      </p>
      <button
        class="primary"
        onclick={compare}
        disabled={busy || !files.every(Boolean) || files[0] === files[1]}
      >
        <GitCompareArrows size={16} />{running ? "Comparing…" : "Compare files"}
      </button>
    </div>
  </div>

  {#if counts && !running}
    {#if !total}
      <div class="notice good row" role="status">
        <CheckCircle2 size={16} />No changes found in the supported application fields.
      </div>
    {:else}
      <div class="panel changes">
        <div class="between wrap">
          <h2>Application changes</h2>
          <button disabled={busy} onclick={exportJson}><Download size={16} />Export JSON</button>
        </div>
        <div class="between controls wrap">
          <div class="row">
            {#each types as [key, label]}
              <button
                aria-pressed={key === kind}
                disabled={!counts[key]}
                onclick={() => {
                  kind = key;
                  search = "";
                  load();
                }}
              >
                {label} <strong>{counts[key].toLocaleString()}</strong>
              </button>
            {/each}
          </div>
          <input
            type="search"
            placeholder="Part, application or vehicle ID"
            aria-label="Search changes"
            value={search}
            oninput={filter}
          />
        </div>
        {#if page?.items.length}
          <table>
            <thead>
              <tr>
                <th>Part</th><th>Application</th><th>Base vehicle ID</th>{#if kind === "modified"}<th>
                    Changed fields
                  </th>{/if}
              </tr>
            </thead>
            <tbody>
              {#each page.items as record}
                <tr>
                  <td>{record.part || "Missing"}</td><td>{record.app_id || "Missing"}</td><td>
                    {record.base_vehicle_id ?? "Missing"}
                  </td>
                  {#if kind === "modified"}<td>{record.changed_fields?.join(", ")}</td>{/if}
                </tr>
              {/each}
            </tbody>
          </table>
          {#if page.matched > 25}
            <div class="row pager">
              <button
                class="icon"
                aria-label="Previous changes"
                disabled={!offset}
                onclick={() => load(offset - 25)}
              >
                <ChevronLeft size={16} />
              </button>
              <span class="small">
                {offset + 1}–{offset + page.items.length} of {page.matched.toLocaleString()}
              </span>
              <button
                class="icon"
                aria-label="Next changes"
                disabled={offset + 25 >= page.matched}
                onclick={() => load(offset + 25)}
              >
                <ChevronRight size={16} />
              </button>
            </div>
          {/if}
        {:else if page}
          <p role="status">No changes match your search.</p>
        {:else if !error}<p role="status">Loading changes…</p>{/if}
      </div>
    {/if}
  {:else if !running}
    <p class="help small">
      To see whether issues were fixed, use Check corrected file on a validation report.
    </p>
  {/if}
</section>

<style>
  .panel.dragging {
    border-color: var(--accent);
    background: var(--accent-wash);
  }
  .files {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    gap: 14px;
    align-items: center;
  }
  .file {
    min-width: 0;
    padding: 19px;
    background: #fbfbfe;
    text-align: left;
    gap: 14px;
    border: 1px dashed #bab6e8;
  }
  .file:hover:not(:disabled) {
    background: #f7f6ff;
    border-color: var(--accent);
  }
  .symbol {
    display: grid;
    place-items: center;
    background: var(--accent-wash);
    color: var(--accent);
    width: 40px;
    height: 40px;
    border-radius: 10px;
  }
  .file strong {
    font-size: 14px;
  }
  .file .ellipsis {
    display: block;
    margin-top: 6px;
    color: var(--accent-strong);
    font-weight: 480;
  }
  .footer {
    margin-top: 20px;
  }
  .help {
    margin-top: 18px;
    text-align: center;
  }
  .changes {
    margin-top: 20px;
  }
  .controls {
    margin: 16px 0;
  }
  .controls .row {
    gap: 6px;
  }
  .controls button {
    min-height: 34px;
    padding: 6px 12px;
    font-size: 12px;
  }
  .controls button[aria-pressed="true"] {
    border-color: #d0ccff;
    background: var(--accent-wash);
    color: var(--accent-strong);
  }
  .controls input[type="search"] {
    max-width: 239px;
    padding: 7px 10px;
    font-size: 12px;
  }
  table {
    table-layout: fixed;
  }
  th {
    background: #f6f7fb;
  }
  .pager {
    margin-top: 16px;
    justify-content: end;
  }
  @media (max-width: 690px) {
    .files {
      grid-template-columns: 1fr;
      gap: 4px;
    }
    .controls .row {
      flex-wrap: wrap;
    }
    td,
    th {
      padding-inline: 3px;
      font-size: 11px;
    }
  }
</style>
