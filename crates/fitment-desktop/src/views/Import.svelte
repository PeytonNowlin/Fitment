<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    ArrowRight,
    CarFront,
    Check,
    CircleCheck,
    CircleDashed,
    Database,
    FileArchive,
    FolderOpen,
    ListFilter,
    LockKeyhole,
    Package,
    RotateCw,
    Unplug,
    X,
  } from "@lucide/svelte";
  let {
    settings,
    dragging,
    busy = $bindable(false),
    onconnected,
    onsave,
    onbasic,
    returnToCheck,
  } = $props();

  const datasets = [
    { kind: "vcdb", label: "Vehicles (VCdb)", icon: CarFront },
    { kind: "pcdb", label: "Parts (PCdb)", icon: Package },
    { kind: "qdb", label: "Qualifiers (Qdb)", icon: ListFilter },
  ];
  let installed = $state({});
  let selected = $state({});
  let problems = $state([]);
  let error = $state("");
  let savedError = $state("");
  let message = $state("");
  let operation = $state("");
  let destination = $state(null);
  let picker;
  let disconnect;
  let active = $derived(Object.keys(installed).length === 3);
  let rows = $derived(datasets.map((d) => ({ ...d, data: selected[d.kind] || installed[d.kind] })));
  let ready = $derived(rows.filter((d) => d.data).length);
  let inputs = $derived(rows.flatMap((d) => (selected[d.kind] ? [selected[d.kind].path] : [])));
  let unchanged = $derived(inputs.length === 0 && active && problems.length === 0);
  let missing = $derived(rows.find((d) => !d.data));

  function nameOf(path) {
    return path.split(/[\\/]/).pop();
  }
  function loaded(data) {
    installed = Object.fromEntries(data.map((row) => [row.kind, row]));
  }

  onMount(async () => {
    if (!settings.refdb_path) return;
    busy = true;
    operation = "Verifying your saved reference set…";
    try {
      loaded(await invoke("reference_status"));
    } catch (e) {
      savedError = String(e);
    } finally {
      busy = false;
      operation = "";
    }
  });

  function replace(row) {
    destination = row;
    picker.showModal();
  }

  async function choose(folder, target = null) {
    if (busy) return;
    if (picker.open) picker.close();
    try {
      const paths = await open({
        directory: folder,
        multiple: !target,
        ...(folder ? {} : { filters: [{ name: "Auto Care ASCII downloads", extensions: ["zip"] }] }),
      });
      if (paths) await inspect(Array.isArray(paths) ? paths : [paths], target);
    } catch (e) {
      error = String(e);
    }
  }

  export function drop(paths) {
    if (!busy && !disconnect.open && !picker.open) inspect(paths);
  }

  async function inspect(paths, target = null) {
    if (busy) return;
    message = "";
    error = "";
    busy = true;
    try {
      for (const path of paths) {
        operation = "Checking " + nameOf(path) + "…";
        problems = problems.filter((item) => item.path !== path);
        try {
          const source = await invoke("inspect_reference", { path });
          const type = datasets.find((d) => d.kind === source.kind);
          if (!type) throw new Error("Choose a supported ASCII download.");
          if (target && target.kind !== source.kind) {
            problems.push({
              path,
              text: "This contains " + type.label + ". Choose " + target.label + " instead.",
            });
          } else if (selected[source.kind] && !target) {
            problems.push({
              path,
              kind: source.kind,
              text:
                type.label + " is already selected. Remove this extra file or replace the selected one.",
            });
          } else {
            selected[source.kind] = { ...source, path };
            if (target) problems = problems.filter((item) => item.kind !== target.kind);
          }
        } catch (e) {
          problems.push({ path, text: String(e) });
        }
      }
    } finally {
      operation = "";
      busy = false;
    }
  }

  function undo(kind) {
    delete selected[kind];
    error = "";
    message = "";
  }

  async function activate(command, args) {
    error = "";
    message = "";
    busy = true;
    operation =
      command === "install_references"
        ? "Importing and verifying all three datasets…"
        : "Verifying the database…";
    let result;
    try {
      result = await invoke(command, args);
      loaded(result.datasets);
      selected = {};
      savedError = "";
      problems = [];
      message = "Your reference set is ready for Enhanced checks.";
    } catch (e) {
      error = String(e) + (active ? " Your previously saved set is unchanged." : "");
    } finally {
      operation = "";
      busy = false;
    }
    if (result) await onconnected(result.settings);
  }

  function install() {
    if (busy || ready !== 3 || problems.length || !inputs.length) return;
    activate("install_references", { inputs, retain: active && inputs.length < 3 });
  }

  async function connect() {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "Fitment database", extensions: ["duckdb"] }],
      });
      if (path) await activate("connect_references", { path });
    } catch (e) {
      error = String(e);
    }
  }

  async function detach() {
    busy = true;
    try {
      await onsave({ ...settings, refdb_path: "" });
      installed = {};
      savedError = "";
      message = "Reference set disconnected. The database and downloads remain on this device.";
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
      disconnect.close();
    }
  }
</script>

<section class="workspace references">
  <div class="page-title">
    <h1>Reference data</h1>
    <p>Use your own authorized Auto Care downloads to enable Enhanced checks.</p>
  </div>
  {#if savedError}<p class="notice warn" role="alert">{savedError}</p>{/if}
  {#if error}<p class="notice danger" role="alert">{error}</p>{/if}
  {#if message}<p class="notice good" role="status">{message}</p>{/if}
  <div class="panel">
    <section class="drop row wrap" class:dragging aria-label="Select reference data">
      <div class="grow">
        <h2>
          {dragging
            ? "Drop downloads here"
            : active
              ? "Update your data"
              : "Drop all three ZIP files here"}
        </h2>
        <p>ASCII downloads or extracted folders</p>
      </div>
      <div class="row wrap">
        <button class="primary" disabled={busy} onclick={() => choose(false)}>
          <FileArchive size={16} />Choose ZIP files
        </button>
        <button disabled={busy} onclick={() => choose(true)}>
          <FolderOpen size={16} />Choose folders
        </button>
      </div>
    </section>
    {#each problems as problem}
      <div class="notice warn between" role="alert">
        <div class="grow"><strong>{nameOf(problem.path)}</strong> · {problem.text}</div>
        <button
          class="icon"
          aria-label={"Remove " + nameOf(problem.path)}
          disabled={busy}
          onclick={() => (problems = problems.filter((p) => p !== problem))}
        >
          <X size={17} />
        </button>
      </div>
    {/each}
    <div class="between status wrap">
      <h2>{ready} of 3 ready</h2>
      {#if busy}<p class="working" role="status">{operation}</p>
      {:else if problems.length}<p class="warn">Resolve the extra or unreadable files above.</p>
      {:else if ready === 2}<p>Add your {missing.label} download.</p>
      {:else if ready === 3}
        <span class="good row">
          <CircleCheck size={16} />{unchanged ? "Connected" : "Ready to import"}
        </span>
      {:else}<p>One download per dataset</p>{/if}
    </div>
    <div class="data">
      {#each rows as row (row.kind)}
        <div class="dataset row">
          <span class="symbol"><row.icon size={20} /></span>
          <div class="grow">
            <h3>{row.label}</h3>
            {#if row.data}
              <p class="ellipsis" title={row.data.name || ""}>
                {row.data.name || row.data.rows.toLocaleString() + " records"} · {row.data.release ||
                  "Date unknown"}
              </p>
            {:else}
              <p>Choose a ZIP file or folder</p>
            {/if}
          </div>
          {#if row.data}
            <span class="pill good"><Check size={14} />{selected[row.kind] ? "Ready" : "Saved"}</span>
          {:else}
            <span class="pill"><CircleDashed size={14} />Missing</span>
          {/if}
          <button
            class="pick"
            disabled={busy}
            aria-label={(row.data ? "Replace " : "Add ") + row.label}
            onclick={() => replace(row)}
          >
            {row.data ? "Replace" : "Add"}
          </button>
          {#if selected[row.kind]}
            <button
              class="icon"
              disabled={busy}
              aria-label={"Undo selection for " + row.label}
              title="Undo selection"
              onclick={() => undo(row.kind)}
            >
              {#if installed[row.kind]}<RotateCw size={15} />{:else}<X size={17} />{/if}
            </button>
          {/if}
        </div>
      {/each}
    </div>
    {#if active && inputs.length && inputs.length < 3}
      <p class="small retained">
        The import will reuse the rows marked Saved. The current set stays available if the update fails.
      </p>
    {/if}
    <div class="between actions wrap">
      <button class="link" disabled={busy} onclick={onbasic}>Run Basic instead</button>
      {#if unchanged && !busy}
        {#if returnToCheck}
          <button class="primary" onclick={() => onconnected(settings)}>
            Use saved set<ArrowRight size={16} />
          </button>
        {:else}
          <span class="muted small">Select a replacement to update a dataset.</span>
        {/if}
      {:else}
        <button
          class="primary"
          disabled={busy || ready < 3 || !!problems.length || !inputs.length}
          onclick={install}
        >
          <Database size={16} />Import and use Enhanced
        </button>
      {/if}
    </div>
  </div>
  <div class="footer between wrap">
    <p class="row"><LockKeyhole size={14} />Imported locally. Original downloads stay unchanged.</p>
    <div class="row wrap">
      <button class="link" disabled={busy || !!inputs.length || !!problems.length} onclick={connect}>
        Connect existing database
      </button>
      {#if settings.refdb_path}
        <button class="link" disabled={busy} onclick={() => disconnect.showModal()}>
          <Unplug size={14} />Disconnect
        </button>
      {/if}
    </div>
  </div>
</section>

<dialog bind:this={picker} aria-labelledby="pick-title">
  <div class="between">
    <h2 id="pick-title">{destination?.label}</h2>
    <button class="icon" aria-label="Close picker" onclick={() => picker.close()}>
      <X size={18} />
    </button>
  </div>
  <p>Select the authorized ASCII download for this dataset.</p>
  <div class="row">
    <button class="primary" onclick={() => choose(false, destination)}>Choose ZIP file</button>
    <button onclick={() => choose(true, destination)}>Choose folder</button>
  </div>
</dialog>
<dialog bind:this={disconnect} aria-labelledby="detach-title">
  <h2 id="detach-title">Disconnect your reference set?</h2>
  <p>
    Enhanced checks will be unavailable until you reconnect a complete set. This leaves the database and
    your original downloads on disk.
  </p>
  <div class="row">
    <button onclick={() => disconnect.close()}>Cancel</button>
    <button class="primary" onclick={detach}>Disconnect set</button>
  </div>
</dialog>

<style>
  .references {
    margin-top: -7px;
  }
  .drop {
    padding: 20px;
    border: 1.5px dashed #b0acf2;
    background: #f9f9ff;
    border-radius: 12px;
  }
  .drop.dragging {
    background: var(--accent-wash);
    border-color: var(--accent);
  }
  .drop h2,
  .status h2 {
    font-size: 16px;
  }
  .drop p,
  .dataset p,
  .status,
  .footer p {
    font-size: 12px;
  }
  .status {
    margin: 21px 0 11px;
  }
  .status .row {
    gap: 6px;
  }
  .status .working {
    color: var(--accent-strong);
  }
  .data {
    border: 1px solid var(--border);
    border-radius: 12px;
  }
  .dataset {
    padding: 13px 16px;
    gap: 14px;
  }
  .dataset:not(:last-child) {
    border-bottom: 1px solid var(--border);
  }
  .dataset h3 {
    font-size: 14px;
  }
  .dataset h3 + p {
    margin-top: 2px;
  }
  .symbol {
    display: grid;
    place-items: center;
    background: #f2f2fb;
    border-radius: 10px;
    color: var(--accent);
    width: 38px;
    height: 38px;
  }
  .pick {
    font-size: 12px;
    min-height: 32px;
    min-width: 78px;
    padding: 7px 12px;
  }
  .dataset .icon {
    margin-left: -12px;
    margin-right: -8px;
  }
  .notice button {
    margin: 0;
  }
  .notice .grow {
    overflow-wrap: anywhere;
  }
  .actions {
    margin-top: 20px;
  }
  .retained {
    margin-top: 14px;
  }
  .footer {
    margin: 14px 2px;
  }
  .footer button {
    font-size: 12px;
  }
  .footer p {
    gap: 6px;
  }
  @media (max-height: 690px) {
    .panel {
      padding: 17px;
    }
    .drop {
      padding: 13px 16px;
    }
    .dataset {
      padding: 9px 14px;
    }
    .status,
    .actions {
      margin-top: 14px;
    }
    .footer {
      margin-top: 8px;
    }
  }
</style>
