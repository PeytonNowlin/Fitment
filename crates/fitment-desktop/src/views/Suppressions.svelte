<script>
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "@tauri-apps/plugin-dialog";

  let { settings } = $props();

  let path = $state("");
  let content = $state("");

  $effect(() => {
    path = settings.suppress_path ?? "";
  });
  let error = $state("");
  let saved = $state(false);

  async function pickOpen() {
    const p = await open({ multiple: false });
    if (p) {
      path = p;
      await load();
    }
  }

  async function load() {
    if (!path) return;
    error = "";
    saved = false;
    try {
      content = await invoke("load_suppressions", { path });
    } catch (e) {
      error = String(e);
    }
  }

  async function pickSave() {
    const p = await save({
      defaultPath: path || ".fitment-ignore",
      filters: [{ name: "Suppressions", extensions: ["fitment-ignore", "txt", ""] }],
    });
    if (p) path = p;
    await doSave();
  }

  async function doSave() {
    if (!path) {
      error = "Set a file path first.";
      return;
    }
    error = "";
    try {
      await invoke("save_suppressions", { path, content });
      saved = true;
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="panel">
  <h2>.fitment-ignore editor</h2>
  <p class="hint">
    One suppression per line. Re-run validation with this file set in Settings to apply.
  </p>
  <label>
    <span>File path</span>
    <div class="row">
      <input bind:value={path} />
      <button type="button" onclick={pickOpen}>Open…</button>
    </div>
  </label>
  <textarea bind:value={content} rows="16" placeholder="# FIT006 app_id=12345"></textarea>
  <div class="row actions">
    <button type="button" onclick={load} disabled={!path}>Reload</button>
    <button class="primary" onclick={pickSave}>Save</button>
    <button class="primary" onclick={doSave} disabled={!path}>Save to path</button>
  </div>
  {#if error}
    <p class="error">{error}</p>
  {/if}
  {#if saved}
    <p class="ok">Saved.</p>
  {/if}
</section>

<style>
  textarea {
    width: 100%;
    max-width: none;
    font-family: ui-monospace, monospace;
    font-size: 0.8125rem;
  }
  .hint {
    font-size: 0.8125rem;
    color: #8b9cb3;
    margin-bottom: 1rem;
  }
  .actions {
    margin-top: 0.75rem;
  }
  .ok {
    color: #6bcf7f;
    font-size: 0.875rem;
  }
</style>
