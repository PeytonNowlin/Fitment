<script>
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    ArrowRight,
    Check,
    CircleAlert,
    Database,
    FileCheck2,
    FileText,
    FolderOpen,
    LockKeyhole,
    Play,
    RotateCcw,
    ShieldCheck,
    X,
  } from "@lucide/svelte";
  import CatalogArt from "../components/CatalogArt.svelte";
  import Findings from "./Findings.svelte";

  let { settings, dragging, busy = $bindable(false), onsetup } = $props();
  let mode = $state("basic");
  let file = $state("");
  let sample = $state(null);
  let result = $state(null);
  let failure = $state("");
  let setupError = $state(false);
  let comparison = $state(false);
  let cancelled = $state(false);
  let dates = $state(null);
  let progress = $state(null);
  let active = $state(null);
  let title = $state();
  let filename = $derived(file.split(/[\\/]/).pop());
  const stages = {
    preparing: "Opening the catalog",
    references: "Loading reference data",
    checking: "Checking applications",
    organizing: "Organizing issues",
  };

  onMount(() => {
    const stop = listen("validation-progress", ({ payload }) => {
      if (payload.id === active) progress = payload;
    });
    return () => {
      stop.then((fn) => fn()).catch(() => {});
    };
  });

  function clear() {
    failure = "";
    setupError = false;
    cancelled = false;
    dates = null;
    progress = null;
    result = null;
  }

  function reset() {
    clear();
    file = "";
    sample = null;
    comparison = false;
    invoke("forget_validation").catch(() => {});
    focusTitle();
  }

  async function focusTitle() {
    await tick();
    title?.focus({ preventScroll: true });
    window.scrollTo(0, 0);
  }

  export function selectEnhanced() {
    mode = "enhanced";
    if (file && !sample && !result) preflight();
  }

  export function selectBasic() {
    mode = "basic";
    if (file && !sample && !result) run();
  }

  export function drop(paths) {
    if (busy) return;
    if (paths.length !== 1 || !/\.xml$/i.test(paths[0])) {
      reset();
      failure = "Choose one ACES XML file. Add reference downloads on the Reference data tab.";
      return;
    }
    start(paths[0], null, false);
  }

  async function choose(compare = false) {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "ACES catalog", extensions: ["xml"] }],
      });
      if (path) await start(path, null, compare);
    } catch (error) {
      failure = String(error);
    }
  }

  function example(corrected = false) {
    start(
      corrected ? "brake-pads-corrected.xml" : "brake-pads.xml",
      corrected ? "corrected" : "original",
      corrected,
    );
  }

  async function start(path, sampleKind, compare) {
    clear();
    file = path;
    sample = sampleKind;
    comparison = compare;
    if (mode === "enhanced") await preflight();
    else await run();
  }

  async function preflight() {
    clear();
    busy = true;
    try {
      dates = await invoke("preview_references", { file });
    } catch (error) {
      failure = String(error);
      setupError = !/catalog header|XML|catalog file/i.test(failure);
    } finally {
      busy = false;
    }
    focusTitle();
  }

  async function run() {
    const reviewedDates = dates;
    clear();
    busy = true;
    const id = crypto.randomUUID?.() ?? Array.from(crypto.getRandomValues(new Uint32Array(4))).join("-");
    active = id;
    focusTitle();
    try {
      const report = await invoke("run_validate", {
        req: { file, mode, sample, id, compare: comparison, dates: reviewedDates },
      });
      if (id === active) result = report;
    } catch (error) {
      if (id === active) {
        failure = String(error);
        setupError = mode === "enhanced" && /reference|Enhanced|VCdb|Qdb|PCdb|Vehicles/i.test(failure);
      }
    } finally {
      if (id === active) {
        active = null;
        busy = false;
        focusTitle();
      }
    }
  }

  function checkAgain() {
    comparison = true;
    start(file, sample, true);
  }

  async function cancel() {
    const id = active;
    if (!id) return;
    active = null;
    clear();
    cancelled = true;
    try {
      await invoke("cancel_validate", { id });
    } catch (error) {
      failure = "Could not confirm cancellation. No results were kept. " + error;
    } finally {
      busy = false;
      focusTitle();
    }
  }
</script>

{#if result}
  <Findings
    {result}
    {sample}
    {settings}
    onnew={reset}
    oncheck={() => choose(true)}
    onretry={checkAgain}
    oncorrect={() => example(true)}
    onsetup={() => {
      reset();
      onsetup();
    }}
  />
{:else}
  <section class="workspace check">
    <div class="page-title">
      <h1 bind:this={title} tabindex="-1">Check a catalog</h1>
      <p>Find fitment issues in an ACES XML file and see how to fix them.</p>
    </div>
    {#if !file}
      {#if failure}<p class="notice danger" role="alert">{failure}</p>{/if}
      <div class="panel start">
        <section class="dropzone" class:dragging aria-label="Open a catalog">
          <CatalogArt />
          <h2>{dragging ? "Drop to start checking" : "Drop your catalog here"}</h2>
          <p>ACES XML · Versions 4.0, 4.1 and 4.2</p>
          <div class="row actions">
            <button class="primary" onclick={() => choose()}>
              <FolderOpen size={17} />Choose XML file
            </button>
            {#if mode === "basic"}
              <button onclick={() => example()}><Play size={15} />Try a sample</button>
            {/if}
          </div>
        </section>
        <fieldset>
          <legend>Validation mode</legend>
          <div class="choices">
            <label class:selected={mode === "basic"}>
              <input type="radio" name="mode" value="basic" bind:group={mode} />
              <span>
                <strong>Basic</strong>
                <span>Check file structure, duplicates and overlapping fitment.</span>
              </span>
            </label>
            <label class:selected={mode === "enhanced"}>
              <input type="radio" name="mode" value="enhanced" bind:group={mode} />
              <span>
                <strong>Enhanced</strong>
                <span>Also verify vehicle, part and qualifier IDs with your reference data.</span>
              </span>
            </label>
          </div>
        </fieldset>
        {#if mode === "enhanced"}
          <div class="enhanced between wrap">
            <div class="row">
              <Database size={16} />{settings.refdb_path
                ? "Your saved data will be checked before each run."
                : "Add your VCdb, PCdb and Qdb downloads to get started."}
            </div>
            <button class="link" onclick={onsetup}>
              {settings.refdb_path ? "Manage data" : "Set up Enhanced"}<ArrowRight size={15} />
            </button>
          </div>
        {/if}
      </div>
      <div class="privacy">
        <LockKeyhole size={14} />Files stay on this device. Your original is never changed.
      </div>
    {:else}
      <div class="panel run">
        <div class="between">
          <div class="row grow">
            <span class="file-icon"><FileText size={23} /></span>
            <div class="grow">
              <h2 class="ellipsis" title={filename}>{filename}</h2>
              <p>{mode === "basic" ? "Basic" : "Enhanced"} check{sample ? " · Sample catalog" : ""}</p>
            </div>
          </div>
          {#if !busy}<button class="icon" aria-label="Remove catalog" onclick={reset}>
              <X size={18} />
            </button>{/if}
        </div>
        {#if active || (busy && !cancelled)}
          <section class="progress" role="status">
            <h3>{active ? stages[progress?.stage ?? "preparing"] : "Checking your reference set"}</h3>
            <progress aria-label="Validation progress" max="100" value={progress?.percent ?? undefined}
            ></progress>
            <p>
              {progress?.applications
                ? progress.applications.toLocaleString() + " applications read"
                : "Your catalog stays on this device."}
            </p>
          </section>
          {#if active}<button onclick={cancel}>Cancel check</button>{/if}
        {:else if dates}
          <div class="review">
            <h2>Review reference dates</h2>
            <p>Using a different release can make a valid ID look missing.</p>
            <table>
              <thead>
                <tr><th>Dataset</th><th>Catalog</th><th>Reference set</th><th>Release</th></tr>
              </thead>
              <tbody>
                {#each dates as row}
                  <tr>
                    <td>{row.label}</td><td>{row.catalog || "Unknown"}</td><td>
                      {row.release || "Unknown"}
                    </td>
                    <td>
                      <span
                        class="pill"
                        class:good={row.status === "match"}
                        class:warn={row.status !== "match"}
                      >
                        {#if row.status === "match"}<Check size={14} />Match{:else}<CircleAlert
                            size={14}
                          />{row.status === "mismatch" ? "Different" : "Unknown"}{/if}
                      </span>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
            <div class="row wrap">
              <button class="primary" onclick={run}><ShieldCheck size={16} />Run Enhanced</button>
              <button onclick={onsetup}>Update data</button>
              <button class="link" onclick={selectBasic}>Run Basic instead</button>
            </div>
          </div>
        {:else if cancelled || failure}
          <div class="notice" class:danger={!!failure} role="alert">
            <h3>{failure ? "Check couldn’t finish" : "Check cancelled"}</h3>
            <p>{failure || "No results were saved. You can try again or choose a different file."}</p>
          </div>
          <div class="row wrap">
            {#if setupError}
              <button class="primary" onclick={onsetup}><Database size={16} />Set up Enhanced</button>
              <button onclick={selectBasic}>Run Basic instead</button>
            {:else}
              <button class="primary" onclick={() => start(file, sample, comparison)}>
                <RotateCcw size={15} />Try again
              </button>
            {/if}
            <button onclick={reset}><FileCheck2 size={16} />Choose another file</button>
          </div>
        {/if}
      </div>
    {/if}
  </section>
{/if}

<style>
  h1:focus {
    outline: 0;
  }
  .start {
    padding: 25px 27px 27px;
    border-radius: 18px;
    box-shadow:
      0 2px 4px #20285904,
      0 10px 30px #20285904;
  }
  .dropzone {
    position: relative;
    isolation: isolate;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: clamp(264px, 39vh, 344px);
    padding: 21px;
    border-radius: 13px;
    border: 1.5px dashed #b0acf2;
    background: #f9f9ff;
    text-align: center;
    overflow: hidden;
  }
  .dropzone::before {
    position: absolute;
    inset: 0;
    content: "";
    z-index: -1;
    opacity: 0.64;
    background: radial-gradient(circle, #c3bfed 1px, transparent 1px) 0 0 / 17px 17px;
    mask-image: linear-gradient(90deg, #0007 0%, transparent 34%, transparent 66%, #0007);
  }
  .dropzone.dragging {
    background: #efeeff;
    border-color: var(--accent);
    box-shadow: inset 0 0 0 2px #c2baff;
  }
  .dropzone h2 {
    font-size: 20px;
    margin-top: 10px;
  }
  .dropzone p {
    font-size: 13px;
  }
  .actions {
    margin-top: 21px;
  }
  .actions button {
    min-height: 41px;
    padding: 10px 17px;
  }
  .actions button:not(.primary) :global(svg) {
    color: var(--accent);
  }
  fieldset {
    margin-top: 23px;
  }
  .choices {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }
  .choices label {
    cursor: pointer;
    display: flex;
    align-items: start;
    gap: 12px;
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 16px;
    transition:
      0.15s background-color,
      0.15s border-color;
  }
  .choices label:hover {
    border-color: #b9b6eb;
  }
  .choices label.selected {
    background: #f8f8ff;
    border-color: #7266e4;
    box-shadow: 0 0 0 0.5px #7266e4;
  }
  .choices input {
    margin-top: 2px;
  }
  .choices strong {
    display: block;
    margin-bottom: 4px;
  }
  .choices span span {
    display: block;
    color: var(--muted);
    font-size: 13px;
  }
  .privacy {
    color: var(--muted);
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    font-size: 12px;
    margin-top: 20px;
  }
  .enhanced {
    margin-top: 14px;
    color: var(--muted);
    font-size: 13px;
  }
  .run {
    padding: 28px;
  }
  .file-icon {
    background: var(--accent-wash);
    color: var(--accent);
    border-radius: 10px;
    padding: 12px;
    display: flex;
  }
  .progress,
  .review {
    margin: 26px 0 18px;
    padding-top: 23px;
    border-top: 1px solid var(--border);
  }
  .progress p,
  .run p {
    font-size: 13px;
  }
  progress {
    display: block;
    width: 100%;
    height: 10px;
    accent-color: var(--accent);
    margin: 15px 0;
  }
  .review table {
    margin-block: 15px 22px;
  }
  @media (min-height: 681px) and (max-height: 780px) {
    .start {
      padding: 20px 23px 23px;
    }
    .dropzone {
      min-height: 36vh;
      padding: 16px;
    }
    .privacy,
    fieldset {
      margin-top: 16px;
    }
    .choices label {
      padding: 14px;
    }
  }
  @media (max-height: 680px) {
    .start {
      padding: 18px;
    }
    .dropzone {
      min-height: 216px;
      padding: 14px;
    }
    .dropzone > :global(svg) {
      height: 76px;
    }
    .dropzone h2 {
      margin-top: 5px;
    }
    .actions,
    .privacy,
    fieldset {
      margin-top: 14px;
    }
    .choices label {
      padding: 12px;
    }
  }
  @media (max-width: 690px) {
    .start {
      padding: 16px;
    }
    .choices {
      grid-template-columns: 1fr;
    }
    .actions {
      flex-wrap: wrap;
      justify-content: center;
    }
  }
</style>
