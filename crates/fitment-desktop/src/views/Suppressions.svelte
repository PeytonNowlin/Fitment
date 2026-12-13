<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { ArrowLeft, Check, FolderOpen } from "@lucide/svelte";
  let { settings, onback, onsave, dirty = $bindable(false), busy = $bindable(false) } = $props();

  let path = $state("");
  let content = $state("");
  let original = $state("");
  let error = $state("");
  let saved = $state("");
  let replace;

  async function read(file) {
    busy = true;
    error = "";
    saved = "";
    try {
      const value = await invoke("load_suppressions", { path: file });
      path = file;
      original = value;
      content = value;
      dirty = false;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  onMount(() => {
    if (settings.suppress_path) read(settings.suppress_path);
  });

  async function choose() {
    replace.close();
    try {
      const file = await open({ multiple: false });
      if (file) await read(file);
    } catch (e) {
      error = String(e);
    }
  }

  async function store(asNew) {
    error = "";
    saved = "";
    busy = true;
    try {
      let target = path;
      if (asNew || !target) {
        target = await save({
          defaultPath: "catalog.fitment-ignore",
          filters: [{ name: "Fitment exclusions", extensions: ["fitment-ignore", "txt"] }],
        });
        if (!target) return;
      }
      await invoke("save_suppressions", { path: target, content });
      path = target;
      original = content;
      dirty = false;
      if (!asNew || settings.suppress_path === path) {
        await onsave({ ...settings, suppress_path: path });
        saved = "Saved. These exclusions will apply to your next catalog check.";
      } else {
        saved = "Copy saved. Select Save and use to apply it to future checks.";
      }
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="workspace">
  <div class="page-title">
    <button class="link" disabled={busy} onclick={onback}><ArrowLeft size={14} />Settings</button>
    <h1>Exclusions</h1>
    <p>Use a separate file for each catalog so reviewed issues stay scoped to the right applications.</p>
  </div>
  <div class="panel">
    <div class="between">
      <h2 class="ellipsis" title={path}>
        {path ? path.split(/[\\/]/).pop() : "New exclusions file"}{dirty ? " · Edited" : ""}
      </h2>
      <button disabled={busy} onclick={() => (dirty ? replace.showModal() : choose())}>
        <FolderOpen size={16} />Open file
      </button>
    </div>
    <p class="hint">
      Enter one rule per line. <code>FIT002:app_id=17</code> excludes one application.
      <code>FIT002</code>
      hides all duplicate warnings. Start a comment with <code>#</code>.
    </p>
    <label for="rules">Exclusion rules</label>
    <textarea
      id="rules"
      rows="7"
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      disabled={busy}
      value={content}
      placeholder="# Example only — FIT002:app_id=17"
      oninput={(event) => {
        content = event.currentTarget.value;
        dirty = content !== original;
        error = "";
        saved = "";
      }}></textarea>
    {#if error}<p role="alert" class="notice danger">{error}</p>{/if}
    {#if saved}<p role="status" class="notice good">{saved}</p>{/if}
    <div class="actions row">
      <button disabled={busy} onclick={() => store(true)}>Save as…</button>
      <button disabled={busy} class="primary" onclick={() => store(false)}>
        <Check size={16} />Save and use
      </button>
    </div>
  </div>
</section>
<dialog bind:this={replace} aria-labelledby="open-title">
  <h2 id="open-title">Unsaved exclusions</h2>
  <p>Opening a different file will discard your edits.</p>
  <div class="row">
    <button onclick={() => replace.close()}>Keep editing</button>
    <button onclick={choose}>Choose another file</button>
  </div>
</dialog>

<style>
  .workspace {
    margin-top: -12px;
  }
  .page-title button {
    margin-bottom: 5px;
  }
  .hint {
    font-size: 13px;
    margin-block: 14px;
  }
  label {
    display: block;
    font-size: 13px;
    font-weight: 600;
    margin-bottom: 6px;
  }
  textarea {
    font-family: "SFMono-Regular", Consolas, monospace;
    resize: vertical;
  }
  .actions {
    justify-content: end;
    margin-top: 16px;
  }
</style>
