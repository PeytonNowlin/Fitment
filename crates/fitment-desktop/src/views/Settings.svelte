<script>
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { Check, FilePenLine, FolderOpen, X } from "@lucide/svelte";
  let { settings, onsave, onignore, dirty = $bindable(false), busy = $bindable(false) } = $props();

  let severity = $state("all");
  let threads = $state("");
  let path = $state("");
  let message = $state("");
  let error = $state("");

  onMount(() => {
    severity = settings.severity === "error" ? "error" : "all";
    threads = settings.threads?.toString() || "";
    path = settings.suppress_path || "";
  });

  function changed() {
    dirty = true;
    error = "";
    message = "";
  }

  async function choose() {
    try {
      const file = await open({ multiple: false });
      if (file) {
        changed();
        path = file;
      }
    } catch (e) {
      error = String(e);
    }
  }

  async function save(event) {
    event.preventDefault();
    busy = true;
    message = "";
    error = "";
    try {
      await onsave({
        ...settings,
        severity,
        threads: threads ? Number(threads) : null,
        suppress_path: path || null,
      });
      dirty = false;
      message = "Settings saved. Changes apply to the next check.";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="workspace">
  <div class="page-title">
    <h1>Settings</h1>
    <p>These preferences apply to your own files on this device.</p>
  </div>

  <form class="panel" onsubmit={save}>
    <div class="field between wrap">
      <div class="grow">
        <label for="filter">Show first</label>
        <p>Only changes the list. Totals and exports include all levels.</p>
      </div>
      <select id="filter" bind:value={severity} onchange={changed}>
        <option value="all">All issues</option>
        <option value="error">Errors only</option>
      </select>
    </div>
    <div class="field">
      <div class="between wrap">
        <div class="grow">
          <h2>Exclusions</h2>
          <p>Skip reviewed issues using a local rules file.</p>
        </div>
        <div class="row">
          <button type="button" onclick={onignore}><FilePenLine size={15} />Edit exclusions</button>
          <button type="button" onclick={choose}><FolderOpen size={15} />Choose file</button>
        </div>
      </div>
      {#if path}
        <div class="notice between">
          <span class="ellipsis" title={path}>{path}</span>
          <button
            type="button"
            class="icon"
            aria-label="Disable exclusions"
            onclick={() => {
              path = "";
              changed();
            }}
          >
            <X size={16} />
          </button>
        </div>
      {/if}
    </div>
    <div class="field between wrap">
      <div class="grow">
        <label for="threads">Enhanced check workers</label>
        <p>Leave this blank to let Fitment choose how many CPU threads to use.</p>
      </div>
      <input
        type="number"
        id="threads"
        min="1"
        max="256"
        step="1"
        placeholder="Automatic"
        value={threads}
        oninput={(event) => {
          threads = event.currentTarget.value;
          changed();
        }}
      />
    </div>
    {#if error}<p class="notice danger" role="alert">{error}</p>{/if}
    <div class="between wrap actions">
      <p class="good" role="status">{message}</p>
      <button class="primary" type="submit" disabled={busy || !dirty}>
        <Check size={16} />Save settings
      </button>
    </div>
  </form>
  <p class="caption">
    Use Reference data to connect, replace or disconnect your local VCdb, PCdb and Qdb set.
  </p>
</section>

<style>
  .field {
    padding-block: 21px;
    border-bottom: 1px solid var(--border);
    gap: 22px;
  }
  .field:first-child {
    padding-top: 2px;
  }
  label,
  h2 {
    display: block;
    font-size: 15px;
    font-weight: 640;
    letter-spacing: -0.015em;
  }
  .field p,
  .actions p {
    font-size: 13px;
    margin-top: 4px;
  }
  input[type="number"],
  select {
    width: 185px;
  }
  .notice {
    margin-bottom: 0;
    padding: 5px 10px 5px 14px;
  }
  .notice button {
    margin: 0;
  }
  .actions {
    margin-top: 20px;
  }
  .caption {
    margin-top: 17px;
    text-align: center;
    font-size: 12px;
  }
</style>
