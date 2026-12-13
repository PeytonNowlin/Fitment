<script>
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";

  let { settings, onvalidated } = $props();

  let file = $state("");
  let mode = $state("basic");
  let running = $state(false);

  $effect(() => {
    file = settings.last_aces_file ?? "";
  });
  let error = $state("");
  let summary = $state(null);

  async function pickFile() {
    const path = await open({
      multiple: false,
      filters: [{ name: "ACES XML", extensions: ["xml"] }],
    });
    if (path) file = path;
  }

  async function runValidate() {
    if (!file) {
      error = "Select an ACES XML file.";
      return;
    }
    running = true;
    error = "";
    summary = null;
    try {
      summary = await invoke("run_validate", {
        req: {
          file,
          mode,
          refdb: mode === "enhanced" ? settings.refdb_path : null,
          severity: settings.severity,
          suppress: settings.suppress_path || null,
          threads: settings.threads,
        },
      });
      onvalidated(summary);
    } catch (e) {
      error = String(e);
    } finally {
      running = false;
    }
  }
</script>

<section class="panel">
  <h2>Validate ACES file</h2>
  <label>
    <span>ACES XML</span>
    <div class="row">
      <input bind:value={file} />
      <button type="button" onclick={pickFile}>Browse…</button>
    </div>
  </label>
  <label>
    <span>Checks</span>
    <select bind:value={mode}>
      <option value="basic">Basic · Skip vehicle, part and qualifier ID checks</option>
      <option value="enhanced">Enhanced · Include VCdb, PCdb and Qdb</option>
    </select>
  </label>
  <button class="primary" onclick={runValidate} disabled={running}>
    {running ? "Validating…" : "Run validation"}
  </button>
  {#if error}
    <p class="error">{error}</p>
  {/if}
</section>

{#if summary}
  <section class="panel">
    <h2>Summary</h2>
    <table>
      <thead>
        <tr><th>Rule</th><th>Findings</th><th>Unique apps</th></tr>
      </thead>
      <tbody>
        {#each Object.entries(summary.by_rule) as [rule, count]}
          <tr>
            <td>{rule}</td>
            <td>{count}</td>
            <td>{summary.unique_apps_by_rule[rule] ?? "—"}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if summary.suppressed_fit006 > 0}
      <p class="hint">
        Suppressed {summary.suppressed_fit006} redundant FIT006 (FIT005 on same app).
      </p>
    {/if}
    {#if summary.collapsed_overlap_cluster > 0}
      <p class="hint">
        Collapsed {summary.collapsed_overlap_cluster} FIT003/FIT004 findings into the most specific
        rule on the same app (see <code>details.also_triggers</code>).
      </p>
    {/if}
    <p class="hint">Open <strong>Findings</strong> in the sidebar to browse results.</p>
  </section>
{/if}

<style>
  .hint {
    font-size: 0.8125rem;
    color: #8b9cb3;
  }
</style>
