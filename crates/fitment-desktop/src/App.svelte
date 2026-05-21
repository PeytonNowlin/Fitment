<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import SettingsView from "./views/Settings.svelte";
  import ImportView from "./views/Import.svelte";
  import ValidateView from "./views/Validate.svelte";
  import FindingsView from "./views/Findings.svelte";
  import DiffView from "./views/Diff.svelte";
  import SuppressionsView from "./views/Suppressions.svelte";

  const nav = [
    { id: "settings", label: "Settings" },
    { id: "import", label: "Reference data" },
    { id: "validate", label: "Validate" },
    { id: "findings", label: "Findings" },
    { id: "diff", label: "Diff" },
    { id: "suppress", label: "Suppressions" },
  ];

  let page = $state("settings");
  let settings = $state(null);
  let summary = $state(null);
  let status = $state("");
  let loadError = $state("");

  async function loadSettings() {
    settings = await invoke("get_settings");
  }

  async function refreshSummary() {
    summary = await invoke("get_last_summary");
  }

  onMount(() => {
    loadSettings()
      .then(refreshSummary)
      .catch((e) => {
        loadError = String(e);
        status = "Failed to load settings.";
      });
  });

  async function onSettingsSaved(next) {
    settings = next;
    await invoke("save_settings", { settings: next });
    status = "Settings saved.";
  }

  async function onValidated(s) {
    summary = s;
    page = "findings";
    status = "Validation complete.";
  }
</script>

<div class="app">
  <aside class="sidebar">
    <h1>Fitment</h1>
    <p class="tagline">ACES 4.2 · FIT001–008</p>
    <nav>
      {#each nav as item}
        <button
          class:active={page === item.id}
          onclick={() => (page = item.id)}
        >
          {item.label}
        </button>
      {/each}
    </nav>
    {#if status}
      <p class="status">{status}</p>
    {/if}
  </aside>

  <main>
    {#if page === "settings" && settings}
      <SettingsView {settings} onsave={onSettingsSaved} />
    {:else if page === "import" && settings}
      <ImportView {settings} />
    {:else if page === "validate" && settings}
      <ValidateView {settings} onvalidated={onValidated} />
    {:else if page === "findings"}
      <FindingsView {summary} />
    {:else if page === "diff"}
      <DiffView />
    {:else if page === "suppress" && settings}
      <SuppressionsView {settings} />
    {:else if loadError}
      <p class="error">{loadError}</p>
    {:else}
      <p>Loading…</p>
    {/if}
  </main>
</div>

<style>
  :global(body) {
    margin: 0;
    font-family:
      system-ui,
      -apple-system,
      sans-serif;
    background: #0f1419;
    color: #e7ecf3;
  }

  .app {
    display: flex;
    min-height: 100vh;
  }

  .sidebar {
    width: 200px;
    padding: 1rem;
    background: #1a2332;
    border-right: 1px solid #2a3548;
  }

  .sidebar h1 {
    margin: 0 0 0.25rem;
    font-size: 1.25rem;
  }

  .tagline {
    margin: 0 0 1rem;
    font-size: 0.75rem;
    color: #8b9cb3;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  nav button {
    text-align: left;
    padding: 0.5rem 0.75rem;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }

  nav button:hover {
    background: #243044;
  }

  nav button.active {
    background: #2d5a8a;
  }

  .status {
    margin-top: 1rem;
    font-size: 0.75rem;
    color: #6bcf7f;
  }

  main {
    flex: 1;
    padding: 1.25rem 1.5rem;
    overflow: auto;
  }

  :global(.panel) {
    background: #1a2332;
    border: 1px solid #2a3548;
    border-radius: 8px;
    padding: 1rem;
    margin-bottom: 1rem;
  }

  :global(.panel h2) {
    margin: 0 0 0.75rem;
    font-size: 1rem;
  }

  :global(label) {
    display: block;
    margin-bottom: 0.75rem;
    font-size: 0.875rem;
  }

  :global(label span) {
    display: block;
    margin-bottom: 0.25rem;
    color: #8b9cb3;
  }

  :global(input, select, textarea) {
    width: 100%;
    max-width: 32rem;
    padding: 0.4rem 0.5rem;
    border: 1px solid #3a4a60;
    border-radius: 4px;
    background: #0f1419;
    color: inherit;
    box-sizing: border-box;
  }

  :global(button.primary) {
    padding: 0.5rem 1rem;
    border: none;
    border-radius: 6px;
    background: #3d7ab8;
    color: #fff;
    cursor: pointer;
  }

  :global(button.primary:disabled) {
    opacity: 0.5;
    cursor: not-allowed;
  }

  :global(.row) {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
  }

  :global(.error) {
    color: #f08080;
    font-size: 0.875rem;
  }

  :global(table) {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.8125rem;
  }

  :global(th, td) {
    text-align: left;
    padding: 0.35rem 0.5rem;
    border-bottom: 1px solid #2a3548;
  }

  :global(th) {
    color: #8b9cb3;
    font-weight: 500;
  }
</style>
