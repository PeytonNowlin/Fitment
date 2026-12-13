<script>
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import {
    ArrowLeft,
    ArrowRight,
    Check,
    ChevronLeft,
    ChevronRight,
    CircleAlert,
    CircleCheck,
    FileCheck2,
    RotateCcw,
    Search,
    TriangleAlert,
  } from "@lucide/svelte";
  import Coverage from "../components/Coverage.svelte";
  import ExportReport from "../components/ExportReport.svelte";
  import Issue from "../components/Issue.svelte";

  let { result, settings, sample, onnew, onretry, oncheck, oncorrect, onsetup } = $props();
  let total = $derived(result.errors + result.warnings + result.info);
  let comparison = $derived(result.comparison);
  let title;
  let page = $state(null);
  let issueIndex = $state(0);
  let issue = $derived(page?.items[issueIndex]);
  let view = $state("current");
  let severity = $state("all");
  let search = $state("");
  let error = $state("");
  let busy = $state(false);
  let seq = 0;
  let debounce;

  function number(n) {
    return n.toLocaleString();
  }
  function count(n, noun) {
    return number(n) + " " + noun + (n === 1 ? "" : "s");
  }

  onMount(() => {
    title.focus({ preventScroll: true });
    if (settings.severity === "error" && !sample) severity = "error";
    if (total) load();
  });
  onDestroy(() => {
    ++seq;
    clearTimeout(debounce);
  });

  async function load(group = null, offset = 0) {
    clearTimeout(debounce);
    const current = ++seq;
    busy = true;
    error = "";
    try {
      const response = await invoke("get_issues", {
        id: result.id,
        query: { view, severity, search, group, offset },
      });
      if (current === seq) {
        issueIndex = 0;
        page = response;
      }
    } catch (e) {
      if (current === seq) {
        error = String(e);
        page = null;
      }
    } finally {
      if (current === seq) busy = false;
    }
  }

  function searchChanged(event) {
    search = event.currentTarget.value;
    ++seq;
    clearTimeout(debounce);
    busy = true;
    debounce = setTimeout(() => load(), 150);
  }

  function chooseView(next) {
    view = next;
    search = "";
    severity = "all";
    page = null;
    load();
  }
</script>

<section class="report">
  <div class="between heading wrap">
    <div class="grow">
      <button class="link back" onclick={onnew}><ArrowLeft size={14} />New catalog</button>
      <h1 tabindex="-1" bind:this={title} title={result.file}>{result.file}</h1>
    </div>
    <div class="row wrap">
      <ExportReport {result} />
      {#if sample === "corrected"}
        <button class="primary" onclick={onnew}><FileCheck2 size={16} />Check your catalog</button>
      {:else}
        <button class="primary" onclick={sample ? oncorrect : oncheck}>
          {sample ? "Check corrected sample" : "Check corrected file"}<ArrowRight size={16} />
        </button>
      {/if}
    </div>
  </div>

  <div class="metrics row wrap" aria-label="Validation summary">
    <span class="mode">
      {result.coverage.mode === "basic" ? "Basic" : "Enhanced"}{sample ? " · Sample" : ""}
    </span>
    <span>{count(result.app_count, "application")}</span>
    <span class:danger={result.errors > 0}>
      <CircleAlert size={16} />{count(result.errors, "error")}
    </span>
    <span class:warn={result.warnings > 0}>
      <TriangleAlert size={16} />{count(result.warnings, "warning")}
    </span>
    {#if result.info}<span>{number(result.info)} informational</span>{/if}
    {#if !sample}<button class="link" onclick={onretry}><RotateCcw size={14} />Check again</button>{/if}
  </div>
  <Coverage coverage={result.coverage} {onsetup} {sample} />

  {#if comparison}
    <section class="comparison" aria-label="Changes since last check">
      <p class="small">
        Compared with <strong>{comparison.file}</strong> · Matched by application, part and issue
      </p>
      {#if comparison.caution}<div class="notice warn" role="status">{comparison.caution}</div>{/if}
      <div class="row wrap">
        <button aria-pressed={view === "current"} onclick={() => chooseView("current")}>
          Current issues
        </button>
        {#each ["resolved", "remaining", "new"] as change}
          <button
            aria-pressed={view === change}
            disabled={!comparison[change]}
            onclick={() => chooseView(change)}
          >
            {#if change === "resolved"}<Check size={15} />{/if}{number(comparison[change])}
            {change}
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if total === 0 && view === "current"}
    <section class="panel clear">
      <div class="checkmark"><CircleCheck size={36} /></div>
      {#if result.coverage.stopped_early}
        <h2>Only the first checks ran</h2>
        <p>Run a complete check before sharing the results.</p>
      {:else if result.coverage.suppressed || result.coverage.filtered}
        <h2>No visible issues</h2>
        <p>Some findings were excluded. Check again without exclusions to see all issues.</p>
      {:else}
        <h2>No issues found</h2>
        {#if sample === "corrected" && comparison?.resolved}
          <p>Application 17 now includes a vehicle. Your sample passed the Basic checks.</p>
        {:else}
          <p>
            Fitment completed the {result.coverage.mode === "basic" ? "Basic" : "Enhanced"} checks for {count(
              result.app_count,
              "application",
            )}.
          </p>
        {/if}
      {/if}
      {#if comparison?.resolved}
        <button class="link" onclick={() => chooseView("resolved")}>
          Review resolved issues<ArrowRight size={15} />
        </button>
      {/if}
    </section>
  {:else}
    <div class="panel results">
      <aside aria-label="Issue groups">
        <div class="between">
          <h2>{view === "resolved" ? "Resolved" : "Issues"}</h2>
          <select
            aria-label="Filter severity"
            value={severity}
            onchange={(event) => {
              severity = event.currentTarget.value;
              load();
            }}
          >
            <option value="all">All levels</option>
            <option value="error">Errors</option>
            <option value="warning">Warnings</option>
            {#if result.info}<option value="info">Info</option>{/if}
          </select>
        </div>
        <label class="search">
          <Search size={16} />
          <input
            type="search"
            aria-label="Search issues"
            placeholder="Part, application or issue"
            value={search}
            oninput={searchChanged}
          />
        </label>
        {#if page?.groups.length}
          <div class="groups">
            {#each page.groups as group}
              <button aria-pressed={page.selected === group.title} onclick={() => load(group.title)}>
                <span
                  class="dot"
                  class:warning={group.severity === "warning"}
                  class:info={group.severity === "info"}
                  class:resolved={view === "resolved"}
                ></span>
                <span class="grow">{group.title}</span><strong>{number(group.count)}</strong>
              </button>
            {/each}
          </div>
        {/if}
        {#if severity !== "all" || search}
          <button class="link reset" onclick={() => chooseView(view)}>Clear filters</button>
        {:else if view === "current" && result.errors && result.warnings}
          <p class="hint">Start with errors. Review warnings after the required fields are fixed.</p>
        {/if}
      </aside>
      <div class="review grow" aria-busy={busy}>
        {#if error}
          <p role="alert" class="notice danger">{error}</p>
          <button onclick={() => load()}>Try again</button>
        {:else if issue}
          {#key view + ":" + issue.index}
            <Issue {issue} id={result.id} previousFile={comparison?.file} />
          {/key}
          {#if page.total > 1}
            <section class="affected">
              <div class="between">
                <h3>Affected records · {number(page.total)}</h3>
                {#if page.total > page.limit}
                  <div class="row">
                    <button
                      class="icon"
                      aria-label="Previous records"
                      disabled={!page.offset}
                      onclick={() => load(page.selected, page.offset - page.limit)}
                    >
                      <ChevronLeft size={16} />
                    </button>
                    <span class="small">
                      {number(page.offset + 1)}–{number(page.offset + page.items.length)}
                    </span>
                    <button
                      class="icon"
                      aria-label="Next records"
                      disabled={page.offset + page.limit >= page.total}
                      onclick={() => load(page.selected, page.offset + page.limit)}
                    >
                      <ChevronRight size={16} />
                    </button>
                  </div>
                {/if}
              </div>
              {#each page.items as item, i}
                <button aria-pressed={i === issueIndex} onclick={() => (issueIndex = i)}>
                  <strong class="ellipsis">{item.part || "No part number"}</strong>
                  <span class="ellipsis">{item.app_id ? "Application " + item.app_id : "Catalog"}</span>
                  <span>{item.line ? "Line " + number(item.line) : ""}</span>
                </button>
              {/each}
            </section>
          {/if}
        {:else if busy}
          <p role="status">Loading issues…</p>
        {:else}
          <h2>No matching issues</h2>
          <p>Try a different part number, application ID or severity.</p>
          <button class="link" onclick={() => chooseView(view)}>Show all issues</button>
        {/if}
      </div>
    </div>
  {/if}
</section>

<style>
  .report {
    margin-top: -15px;
  }
  .heading {
    align-items: end;
  }
  .heading h1 {
    font-size: 25px;
    margin-top: 4px;
    overflow-wrap: anywhere;
  }
  .back {
    color: var(--muted);
    font-size: 12px;
  }
  h1:focus {
    outline: none;
  }
  .metrics {
    margin-block: 14px 16px;
    gap: 10px 19px;
    font-size: 13px;
    color: var(--muted);
    font-weight: 520;
  }
  .metrics span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .metrics .mode {
    background: #e9eaf3;
    color: #444d66;
    border-radius: 7px;
    padding: 4px 9px;
    font-size: 12px;
  }
  .metrics button {
    margin-left: auto;
  }
  .comparison {
    margin-top: 18px;
  }
  .comparison .row {
    gap: 6px;
    margin-top: 7px;
  }
  .comparison button {
    min-height: 32px;
    padding: 7px 12px;
    font-size: 12px;
  }
  button[aria-pressed="true"] {
    color: var(--accent-strong);
    background: var(--accent-wash);
    border-color: #c9c4ff;
  }
  .results {
    display: grid;
    grid-template-columns: minmax(242px, 31%) 1fr;
    align-items: stretch;
    padding: 0;
    margin-top: 18px;
  }
  aside {
    min-width: 0;
    border-right: 1px solid var(--border);
    padding: 20px 17px;
  }
  aside h2 {
    font-size: 17px;
  }
  aside select {
    width: auto;
    max-width: 55%;
    min-height: 32px;
    padding: 5px 9px;
    font-size: 12px;
  }
  .search {
    position: relative;
    display: block;
    color: var(--muted);
    margin-block: 14px;
  }
  .search :global(svg) {
    position: absolute;
    left: 11px;
    top: 11px;
    pointer-events: none;
  }
  .search input[type="search"] {
    padding-left: 34px;
    font-size: 12px;
  }
  .groups {
    display: grid;
    gap: 5px;
    max-height: 50vh;
    overflow-y: auto;
    padding: 3px;
    margin: -3px;
  }
  .groups button,
  .affected button[aria-pressed] {
    border-color: transparent;
    text-align: left;
    box-shadow: none;
  }
  .groups button {
    justify-content: start;
    gap: 9px;
    line-height: 1.42;
    padding: 11px 12px;
  }
  .groups button[aria-pressed="true"],
  .groups button[aria-pressed="true"]:hover {
    background: var(--accent-wash);
    color: var(--accent-strong);
  }
  .groups strong {
    font-size: 12px;
    font-weight: 630;
    padding: 1px 6px;
    background: #19223a0b;
    border-radius: 6px;
  }
  .dot {
    width: 7px;
    height: 7px;
    background: #d34555;
    border-radius: 50%;
    flex-shrink: 0;
  }
  .dot.warning {
    background: #c88119;
  }
  .dot.info {
    background: #687792;
  }
  .dot.resolved {
    background: var(--green);
  }
  .hint,
  .reset {
    margin-top: 15px;
    font-size: 12px;
  }
  .review {
    padding: 22px 26px;
  }
  .affected {
    margin-top: 18px;
    border-top: 1px solid var(--border);
    padding-top: 16px;
  }
  .affected > .between {
    margin-bottom: 9px;
  }
  .affected button[aria-pressed] {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    width: 100%;
    font-size: 12px;
  }
  .clear {
    margin-top: 20px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 44px 28px;
    text-align: center;
  }
  .clear h2 {
    margin: 16px 0 2px;
    font-size: 22px;
  }
  .clear button {
    margin-top: 12px;
  }
  .checkmark {
    display: grid;
    place-items: center;
    background: var(--green-wash);
    color: var(--green);
    width: 66px;
    height: 66px;
    border-radius: 50%;
  }
  @media (max-height: 680px) {
    .report {
      margin-top: -12px;
    }
    .metrics {
      margin-block: 10px;
    }
    .review {
      padding: 15px 19px;
    }
    .results {
      margin-top: 13px;
    }
  }
  @media (max-width: 880px) {
    .review {
      padding-inline: 17px;
    }
    aside {
      padding: 16px 13px;
    }
    .heading h1 {
      font-size: 22px;
    }
    .heading button {
      padding-inline: 10px;
    }
  }
  @media (max-width: 690px) {
    .results {
      grid-template-columns: 1fr;
    }
    aside {
      border-right: 0;
      border-bottom: 1px solid var(--border);
    }
    .heading {
      align-items: start;
      flex-direction: column;
    }
  }
</style>
