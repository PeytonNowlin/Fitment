<script>
  import { onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Check, CircleAlert, Copy, Lightbulb, TriangleAlert, UserRound } from "@lucide/svelte";
  let { issue, id, previousFile } = $props();
  let copied = $state(false);
  let manual = $state(false);
  let snippets = $state([]);
  let pending = $state(false);
  let timeout;
  let resolved = $derived(issue.status === "resolved");

  onDestroy(() => clearTimeout(timeout));

  async function copy() {
    manual = false;
    try {
      await invoke("copy_text", { text: issue.share });
      copied = true;
      clearTimeout(timeout);
      timeout = setTimeout(() => (copied = false), 2300);
    } catch {
      manual = true;
    }
  }

  async function details(event) {
    if (!event.currentTarget.open || snippets.length || pending || resolved || !issue.app_id) return;
    pending = true;
    const sources = issue.related_app ? [false, true] : [false];
    snippets = await Promise.all(
      sources.map(async (related) => {
        try {
          return await invoke("get_snippet", { id, index: issue.index, related });
        } catch (error) {
          return String(error);
        }
      }),
    );
    pending = false;
  }
</script>

<section class="detail" aria-labelledby="issue-title">
  <div class="between">
    <div class="row grow">
      {#if resolved}
        <span class="pill good"><Check size={14} />Resolved</span>
      {:else if issue.severity === "error"}
        <span class="pill danger"><CircleAlert size={14} />Error</span>
      {:else if issue.severity === "warning"}
        <span class="pill warn"><TriangleAlert size={14} />Warning</span>
      {:else}<span class="pill">Info</span>{/if}
      {#if !resolved && issue.status !== "current"}<span class="pill">
          {issue.status === "new" ? "New" : "Remaining"}
        </span>{/if}
    </div>
    <button class="copy" class:good={copied} onclick={copy}>
      {#if copied}<Check size={15} />Copied{:else}<Copy size={15} />Copy issue{/if}
    </button>
  </div>
  <span class="sr-only" role="status">{copied ? "Issue copied" : ""}</span>
  {#if manual}
    <label class="manual">
      Your clipboard is unavailable. Select and copy this text.
      <textarea readonly rows="6" value={issue.share} onfocus={(event) => event.target.select()}
      ></textarea>
    </label>
  {/if}
  {#if resolved}<p class="small">From the previous file · {previousFile}</p>{/if}
  <h2 id="issue-title">{issue.guide.title}</h2>
  <p>{issue.guide.reason}</p>
  {#if issue.detail}<p class="reference">{issue.detail}</p>{/if}
  <dl>
    {#if issue.part}<div>
        <dt>Part</dt>
        <dd>{issue.part}</dd>
      </div>{/if}
    {#if issue.app_id}<div>
        <dt>Application</dt>
        <dd>{issue.app_id}</dd>
      </div>{/if}
    {#if issue.line}<div>
        <dt>XML line</dt>
        <dd>{issue.line.toLocaleString()}</dd>
      </div>{/if}
    {#if issue.related_app}
      <div>
        <dt>Related application</dt>
        <dd>
          {issue.related_app}{#if issue.related_line}
            <span>· Line {issue.related_line.toLocaleString()}</span>{/if}
        </dd>
      </div>
    {/if}
  </dl>
  {#if !resolved}
    <div class="fix">
      <h3 class="row"><Lightbulb size={17} />How to fix it</h3>
      <p>{issue.guide.action}</p>
      <div class="row owner"><UserRound size={14} />{issue.guide.owner}</div>
    </div>
  {/if}
  <details ontoggle={details}>
    <summary>Technical details</summary>
    <p class="technical"><code>{issue.rule_id}</code> · {issue.message}</p>
    {#if pending}<p role="status">Reading the original XML…</p>{/if}
    {#each snippets as text, index}
      <p class="small">Application {index ? issue.related_app : issue.app_id}</p>
      <pre>{text}</pre>
    {/each}
  </details>
</section>

<style>
  h2 {
    font-size: 22px;
    margin-top: 8px;
  }
  h2 + p {
    margin-top: 5px;
  }
  .copy {
    font-size: 12px;
    padding: 7px 12px;
    min-height: 33px;
  }
  .manual {
    display: block;
    margin-top: 12px;
    font-size: 13px;
  }
  .manual textarea {
    margin-top: 7px;
  }
  .reference {
    font-size: 13px;
    color: var(--ink);
    margin-top: 8px;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    margin: 19px 0;
    gap: 14px 32px;
  }
  dt {
    font-size: 12px;
    color: var(--muted);
  }
  dd {
    font-size: 14px;
    margin: 2px 0 0;
    font-weight: 650;
  }
  dd span {
    font-size: 12px;
    font-weight: 480;
    color: var(--muted);
  }
  .fix {
    background: #f6f6fc;
    padding: 15px 18px;
    border-radius: 10px;
  }
  .fix h3 {
    color: var(--accent-strong);
    font-size: 14px;
    gap: 7px;
  }
  .fix p {
    color: #313b52;
    margin-top: 6px;
    line-height: 1.52;
  }
  .owner {
    color: var(--muted);
    font-size: 12px;
    font-weight: 520;
    gap: 6px;
    margin-top: 10px;
  }
  details {
    margin-top: 18px;
  }
  .technical {
    margin-block: 12px;
    font-size: 13px;
  }
  .technical code {
    font-weight: bold;
    color: var(--ink);
  }
  pre {
    margin-top: 6px;
  }
  @media (max-height: 680px) {
    h2 {
      margin-top: 4px;
      font-size: 20px;
    }
    dl {
      margin: 12px 0;
    }
    .fix {
      padding: 12px 15px;
    }
    details {
      margin-top: 12px;
    }
  }
</style>
