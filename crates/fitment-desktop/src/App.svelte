<script>
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { CircleHelp, Database, FileCheck2, GitCompareArrows, Settings2, X } from "@lucide/svelte";
  import mark from "./mark.svg";
  import "./style.css";
  import Settings from "./views/Settings.svelte";
  import Import from "./views/Import.svelte";
  import Validate from "./views/Validate.svelte";
  import Diff from "./views/Diff.svelte";
  import Suppressions from "./views/Suppressions.svelte";

  const nav = [
    { id: "check", label: "Check catalog", icon: FileCheck2 },
    { id: "compare", label: "Compare", icon: GitCompareArrows },
    { id: "data", label: "Reference data", icon: Database },
  ];

  let page = $state("check");
  let settings = $state(null);
  let problem = $state("");
  let help;
  let check = $state();
  let setup = $state();
  let main;
  let dragging = $state(false);
  let busy = $state(false);
  let setupRequested = $state(false);
  let dirty = $state(false);
  let compare = $state();
  let nextView;
  let discard;

  async function go(next) {
    if (busy) return;
    if (dirty && page !== next) {
      nextView = next;
      discard.showModal();
      return;
    }
    page = next;
    dragging = false;
    await tick();
    main?.focus({ preventScroll: true });
    window.scrollTo(0, 0);
  }

  async function save(next) {
    await invoke("save_settings", { settings: next });
    settings = next;
  }

  async function connected(next) {
    settings = next;
    if (setupRequested && next.refdb_path) {
      setupRequested = false;
      await go("check");
      check?.selectEnhanced();
    }
  }

  function drop({ payload }) {
    if (busy || help?.open || discard?.open) return;
    dragging = payload.type === "enter" || payload.type === "over";
    if (payload.type !== "drop") return;
    if (page === "check") check?.drop(payload.paths);
    if (page === "data") setup?.drop(payload.paths);
    if (page === "compare") compare?.drop(payload.paths);
  }

  onMount(() => {
    let closed = false;
    let unlisten;
    invoke("get_settings")
      .then((value) => (settings = value))
      .catch(() => {
        settings = {
          refdb_path: "",
          severity: "warning",
          threads: null,
          suppress_path: null,
          last_aces_file: null,
        };
        problem = "Couldn't load preferences. You can still check a catalog in Basic.";
      });
    getCurrentWebview()
      .onDragDropEvent(drop)
      .then((stop) => {
        if (closed) stop();
        else unlisten = stop;
      })
      .catch(() => (problem = "Drag and drop is unavailable. Use the file picker instead."));
    return () => {
      closed = true;
      unlisten?.();
    };
  });
</script>

<header class="appbar">
  <div class="bar-content">
    <div class="brand"><img src={mark} alt="" width="33" height="33" />Fitment</div>
    <nav aria-label="Workspace">
      {#each nav as item}
        <button
          class="nav-item"
          aria-current={page === item.id ? "page" : undefined}
          disabled={busy && page !== item.id}
          onclick={() => {
            setupRequested = false;
            go(item.id);
          }}
        >
          <item.icon size={17} />
          {item.label}
        </button>
      {/each}
    </nav>
    <div class="toolbar">
      <button class="icon" aria-label="Help" title="Help" onclick={() => help.showModal()}>
        <CircleHelp size={19} />
      </button>
      <button
        class="icon"
        disabled={busy}
        aria-label="Settings"
        title="Settings"
        aria-current={page === "settings" || page === "ignore" ? "page" : undefined}
        onclick={() => go("settings")}
      >
        <Settings2 size={19} />
      </button>
    </div>
  </div>
</header>

<main tabindex="-1" bind:this={main}>
  {#if problem}
    <div class="notice warn" role="status">
      {problem}
      <button class="icon" aria-label="Dismiss" onclick={() => (problem = "")}><X size={16} /></button>
    </div>
  {/if}
  {#if settings}
    <div hidden={page !== "check"}>
      <Validate
        bind:this={check}
        {settings}
        {dragging}
        bind:busy
        onsetup={() => {
          setupRequested = true;
          go("data");
        }}
      />
    </div>
    {#if page === "data"}
      <Import
        bind:this={setup}
        {settings}
        {dragging}
        bind:busy
        onconnected={connected}
        onsave={save}
        returnToCheck={setupRequested}
        onbasic={() => {
          setupRequested = false;
          go("check");
          check?.selectBasic();
        }}
      />
    {:else if page === "compare"}
      <Diff bind:this={compare} bind:busy {dragging} />
    {:else if page === "settings"}
      <Settings bind:dirty bind:busy {settings} onsave={save} onignore={() => go("ignore")} />
    {:else if page === "ignore"}
      <Suppressions bind:dirty bind:busy {settings} onsave={save} onback={() => go("settings")} />
    {/if}
  {:else}
    <p role="status">Opening Fitment…</p>
  {/if}
</main>

<dialog bind:this={discard} aria-labelledby="discard-title">
  <h2 id="discard-title">Unsaved changes</h2>
  <p>Save your changes before leaving, or discard them to continue.</p>
  <div class="row">
    <button class="primary" onclick={() => discard.close()}>Keep editing</button>
    <button
      onclick={() => {
        dirty = false;
        discard.close();
        go(nextView);
      }}
    >
      Discard changes
    </button>
  </div>
</dialog>

<dialog bind:this={help} aria-labelledby="help-title">
  <div class="between">
    <h2 id="help-title">Checking your first catalog</h2>
    <button class="icon" aria-label="Close help" onclick={() => help.close()}><X size={19} /></button>
  </div>
  <p>Fitment checks ACES XML files. An application is one record connecting a part to a vehicle.</p>
  <ol>
    <li>
      <strong>Try a sample</strong> or choose your own XML file. Basic checks the file structure, duplicates
      and possible overlaps.
    </li>
    <li>
      <strong>Review errors first.</strong> Open an issue to see the affected part and suggested fix. Use Copy
      issue or export a CSV for your supplier.
    </li>
    <li>
      <strong>Check the corrected file</strong> to see what changed. Your original is always left untouched.
    </li>
  </ol>
  <p>
    Enhanced adds ID checks with your own VCdb, PCdb and Qdb downloads. Fitment uses a subset of ACES 4.2
    rules and can read 4.0 and 4.1 with a warning.
  </p>
  <p class="muted">
    To report a problem, open an issue at github.com/PeytonNowlin/Fitment with the rule ID and a
    synthetic example. Keep customer catalogs and licensed data private.
  </p>
  <button class="primary" onclick={() => help.close()}>Got it</button>
</dialog>
