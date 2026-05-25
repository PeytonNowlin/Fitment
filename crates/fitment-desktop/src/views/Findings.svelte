<script>
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";

  let { summary } = $props();

  let ruleFilter = $state("");
  let appFilter = $state("");
  let messageFilter = $state("");
  let offset = $state(0);
  const limit = 500;
  let page = $state({ total: 0, items: [] });
  let loading = $state(false);
  let error = $state("");

  async function loadPage() {
    loading = true;
    error = "";
    try {
      page = await invoke("get_findings_page", {
        query: {
          offset,
          limit,
          rule_id: ruleFilter || null,
          app_id: appFilter || null,
          message_contains: messageFilter || null,
        },
      });
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function applyFilters() {
    offset = 0;
    loadPage();
  }

  function prev() {
    offset = Math.max(0, offset - limit);
    loadPage();
  }

  function next() {
    if (offset + limit < page.total) {
      offset += limit;
      loadPage();
    }
  }

  async function exportFormat(format) {
    const path = await save({
      filters: [
        {
          name: format.toUpperCase(),
          extensions:
            format === "sarif"
              ? ["sarif"]
              : format === "ndjson"
                ? ["ndjson", "jsonl"]
                : ["json"],
        },
      ],
    });
    if (!path) return;
    try {
      await invoke("export_report", { req: { format, path } });
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => {
    loadPage();
  });

  function locationLabel(loc) {
    if (loc.byte_offset != null && (loc.line == null || loc.line === 1)) {
      return `byte ${loc.byte_offset}`;
    }
    if (loc.line != null && loc.column != null) {
      return `L${loc.line}:C${loc.column}`;
    }
    if (loc.line != null) return `L${loc.line}`;
    if (loc.byte_offset != null) return `byte ${loc.byte_offset}`;
    return "—";
  }
</script>

{#if summary}
  <section class="panel compact">
    <h2>Rule counts</h2>
    <div class="chips">
      {#each Object.entries(summary.by_rule) as [rule, n]}
        <span class="chip">{rule}: {n}</span>
      {/each}
    </div>
  </section>
{/if}

<section class="panel">
  <h2>Findings</h2>
  <div class="filters row">
    <label>
      <span>Rule</span>
      <input bind:value={ruleFilter} placeholder="FIT005" />
    </label>
    <label>
      <span>App ID</span>
      <input bind:value={appFilter} />
    </label>
    <label>
      <span>Message contains</span>
      <input bind:value={messageFilter} />
    </label>
    <button class="primary" onclick={applyFilters}>Filter</button>
  </div>
  <div class="row export">
    <button type="button" onclick={() => exportFormat("json")}>Export JSON</button>
    <button type="button" onclick={() => exportFormat("sarif")}>Export SARIF</button>
    <button type="button" onclick={() => exportFormat("ndjson")}>Export NDJSON</button>
  </div>
  {#if error}
    <p class="error">{error}</p>
  {/if}
  {#if loading}
    <p>Loading…</p>
  {:else if page.total === 0 && !summary}
    <p class="hint">No validation has run yet. Open <strong>Validate</strong> to start.</p>
  {:else if page.total === 0}
    <p class="hint">
      No findings at the current severity threshold. Lower it to
      <code>warning</code> in <strong>Settings</strong> and re-run validation
      to see version notes and other non-error findings.
    </p>
  {:else}
    <p class="hint">
      Showing {offset + 1}–{Math.min(offset + limit, page.total)} of {page.total}
    </p>
    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th>Rule</th>
            <th>Severity</th>
            <th>App</th>
            <th title="Byte offset for single-line ACES exports; L{line}:C{col} for multi-line files."
              >Location</th
            >
            <th>Message</th>
          </tr>
        </thead>
        <tbody>
          {#each page.items as f}
            <tr>
              <td>
                {f.rule_id}
                {#if f.details?.also_triggers?.length}
                  <span class="also">+ {f.details.also_triggers.join(", ")}</span>
                {/if}
              </td>
              <td>{f.severity}</td>
              <td>{f.location.app_id ?? "—"}</td>
              <td class="loc">{locationLabel(f.location)}</td>
              <td class="msg">{f.message}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="row pager">
      <button type="button" onclick={prev} disabled={offset === 0}>Previous</button>
      <button type="button" onclick={next} disabled={offset + limit >= page.total}
        >Next</button
      >
    </div>
  {/if}
</section>

<style>
  .compact h2 {
    margin-bottom: 0.5rem;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .chip {
    font-size: 0.75rem;
    padding: 0.2rem 0.5rem;
    background: #243044;
    border-radius: 4px;
  }
  .filters label {
    flex: 1;
    min-width: 8rem;
  }
  .export {
    margin-bottom: 0.75rem;
  }
  .table-wrap {
    max-height: 420px;
    overflow: auto;
  }
  .msg {
    max-width: 28rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .also {
    display: inline-block;
    margin-left: 0.4rem;
    font-size: 0.7rem;
    color: #8b9cb3;
  }
  .loc {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.8125rem;
    white-space: nowrap;
  }
  .hint {
    color: #8b9cb3;
    font-size: 0.8125rem;
  }
  .pager {
    margin-top: 0.75rem;
  }
</style>
