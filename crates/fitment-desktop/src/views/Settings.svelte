<script>
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";

  let { settings, onsave } = $props();

  let draft = $state(null);
  let stats = $state(null);

  $effect(() => {
    draft = {
      refdb_path: settings.refdb_path,
      severity: settings.severity,
      threads: settings.threads,
      suppress_path: settings.suppress_path ?? "",
      last_aces_file: settings.last_aces_file,
    };
  });
  let error = $state("");
  let loading = $state(false);

  async function refreshStats() {
    loading = true;
    error = "";
    try {
      stats = await invoke("refdb_status", { path: draft.refdb_path });
    } catch (e) {
      stats = null;
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function pickRefdb() {
    const path = await open({
      multiple: false,
      filters: [{ name: "DuckDB", extensions: ["duckdb"] }],
    });
    if (path) {
      draft.refdb_path = path;
    }
  }

  async function pickSuppress() {
    const path = await open({
      multiple: false,
      filters: [{ name: "Ignore file", extensions: ["fitment-ignore", "txt", ""] }],
    });
    if (path) {
      draft.suppress_path = path;
    }
  }

  function save() {
    onsave(draft);
  }
</script>

{#if draft}
<section class="panel">
  <h2>Reference database</h2>
  <label>
    <span>Refdb path</span>
    <div class="row">
      <input bind:value={draft.refdb_path} />
      <button type="button" onclick={pickRefdb}>Browse…</button>
    </div>
  </label>
  <label>
    <span>Default severity</span>
    <select bind:value={draft.severity}>
      <option value="error">error</option>
      <option value="warning">warning</option>
      <option value="info">info</option>
      <option value="all">all</option>
    </select>
  </label>
  <label>
    <span>Threads (optional)</span>
    <input
      type="number"
      min="1"
      placeholder="auto"
      value={draft.threads ?? ""}
      oninput={(e) => {
        const v = e.currentTarget.value;
        draft.threads = v ? parseInt(v, 10) : null;
      }}
    />
  </label>
  <label>
    <span>Suppressions file (.fitment-ignore)</span>
    <div class="row">
      <input
        bind:value={draft.suppress_path}
        placeholder="optional"
      />
      <button type="button" onclick={pickSuppress}>Browse…</button>
    </div>
  </label>
  <div class="row">
    <button class="primary" onclick={save}>Save settings</button>
    <button type="button" onclick={refreshStats} disabled={loading}>
      {loading ? "Loading…" : "Refresh refdb status"}
    </button>
  </div>
  {#if error}
    <p class="error">{error}</p>
  {/if}
</section>
{/if}

{#if stats}
  <section class="panel">
    <h2>Refdb status</h2>
    <table>
      <tbody>
        {#each Object.entries(stats.meta) as [k, v]}
          <tr><th>{k}</th><td>{v}</td></tr>
        {/each}
        {#if stats.base_vehicles != null}
          <tr><th>base_vehicle rows</th><td>{stats.base_vehicles}</td></tr>
        {/if}
        {#if stats.part_types != null}
          <tr><th>part_type rows</th><td>{stats.part_types}</td></tr>
        {/if}
        {#if stats.qualifiers != null}
          <tr><th>qualifier rows</th><td>{stats.qualifiers}</td></tr>
        {/if}
      </tbody>
    </table>
    <p class="hint">
      Match <code>VcdbVersionDate</code> in your ACES header to the refdb drop you imported.
    </p>
  </section>
{/if}

<style>
  .hint {
    margin-top: 0.75rem;
    font-size: 0.8125rem;
    color: #8b9cb3;
  }
</style>
