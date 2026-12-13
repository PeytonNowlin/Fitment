<script>
  import { Database, Info, ShieldCheck, X } from "@lucide/svelte";
  let { coverage, onsetup, sample } = $props();
  let dialog;
  let basic = $derived(coverage.mode === "basic");
  let uncertain = $derived(coverage.references?.some((row) => row.status !== "match"));
  const labels = {
    FIT001: "Catalog structure",
    FIT002: "Duplicate applications",
    FIT003: "Possible overlaps",
    FIT004: "Different quantities or notes",
    FIT005: "Base vehicle IDs",
    FIT006: "Supported vehicle options",
    FIT007: "Part types and positions",
    FIT008: "Qualifier IDs",
  };
</script>

<div class="coverage between" class:attention={uncertain || coverage.stopped_early}>
  <div class="row grow">
    {#if basic || uncertain || coverage.stopped_early}<Info size={17} />{:else}<ShieldCheck
        size={17}
      />{/if}
    <span>
      {#if coverage.stopped_early}Only structure checks finished.
      {:else if basic}Vehicle, part and qualifier IDs were not checked.
      {:else if uncertain}Reference dates differ or are unknown. Verify releases before changing IDs.
      {:else}Checked supported vehicle, part and qualifier IDs against your local data.{/if}
    </span>
  </div>
  <button class="link" onclick={() => dialog.showModal()}>What was checked?</button>
</div>

{#if coverage.suppressed || coverage.filtered}
  <div class="notice warn" role="status">
    {coverage.suppressed.toLocaleString()} excluded by your rules · {coverage.filtered.toLocaleString()} filtered
    during validation. Check again without exclusions to see every issue.
  </div>
{/if}

<dialog bind:this={dialog} aria-labelledby="coverage-title">
  <div class="between">
    <h2 id="coverage-title">{basic ? "Basic" : "Enhanced"} check</h2>
    <button class="icon" aria-label="Close coverage" onclick={() => dialog.close()}>
      <X size={18} />
    </button>
  </div>
  <p>Catalog version {coverage.input_version ?? "unknown"} · ACES {coverage.rules_version} rules</p>
  <ul>
    {#each [...coverage.checked, ...coverage.skipped] as id}
      <li class="between">
        <div class="row"><code>{id}</code>{labels[id] || id}</div>
        {#if coverage.checked.includes(id)}<span class="good">Checked</span>{:else}<span class="muted">
            Skipped
          </span>{/if}
      </li>
    {/each}
  </ul>
  {#if coverage.references?.length}
    <table>
      <thead><tr><th>Dataset</th><th>Catalog</th><th>Local release</th></tr></thead>
      <tbody>
        {#each coverage.references as row}
          <tr class:warn={row.status !== "match"}>
            <td>{row.label}</td><td>{row.catalog || "Unknown"}</td><td>{row.release || "Unknown"}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <p>
    Fitment checks a subset of ACES. It cannot confirm physical compatibility, interpret every qualifier
    or certify full schema compliance.
  </p>
  <div class="between">
    {#if !sample && !coverage.stopped_early}
      <button
        class="link"
        onclick={() => {
          dialog.close();
          onsetup();
        }}
      >
        <Database size={16} />{basic ? "Set up Enhanced" : "Manage reference data"}
      </button>
    {/if}
    <button class="primary" onclick={() => dialog.close()}>Done</button>
  </div>
</dialog>

<style>
  .coverage {
    color: #423b86;
    background: #eeeffd;
    border-radius: 10px;
    padding: 9px 16px;
    font-size: 13px;
  }
  .coverage.attention {
    color: #875116;
    background: var(--amber-wash);
  }
  .coverage button {
    font-size: 12px;
  }
  dialog {
    width: min(560px, 95%);
  }
  ul {
    padding: 0;
    margin: 12px 0;
  }
  li.between {
    margin: 0;
    padding: 7px 0;
    border-top: 1px solid var(--border);
  }
  code {
    color: var(--muted);
  }
  li > span {
    font-size: 12px;
    font-weight: 570;
  }
  td,
  th {
    padding-inline: 4px;
  }
</style>
