<script lang="ts">
  import { grouped, type PreviewData } from "../lib/types";

  // `tokens`: what this file adds to the snapshot (same number as in the tree); `reason`: plain-words reason.
  let { data, tokens, reason }: { data: PreviewData | null; tokens?: number; reason?: string } = $props();
  const shown = $derived(tokens ?? data?.tokens);
  // Drawing megabytes of text freezes the window; the snapshot itself always has the whole file.
  const LIMIT = 200_000;
</script>

<div class="preview">
  {#if !data}
    <div class="empty">
      <p>Select a file to see exactly what goes into the snapshot.</p>
      <p class="muted">Comments and extra blank lines are already removed here, the same way they will be in the output.</p>
    </div>
  {:else}
    <header>
      <span class="path" title={data.path}>{data.path}</span>
      {#if data.included && shown !== undefined}
        <span class="muted">{grouped(shown)} tokens</span>
      {/if}
    </header>
    {#if data.included && data.text !== undefined}
      {#if data.text}
        <pre><code>{data.text.slice(0, LIMIT)}</code></pre>
        {#if data.text.length > LIMIT}
          <p class="cut muted">Preview stops here. The snapshot will contain the whole file.</p>
        {/if}
      {:else}
        <p class="empty muted">This file is empty once comments and blank lines are removed.</p>
      {/if}
    {:else}
      <div class="empty">
        <p>Not in the snapshot</p>
        <p class="muted">{reason ?? "Excluded."}</p>
      </div>
    {/if}
  {/if}
</div>

<style>
  .preview {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
    padding: 14px 20px 10px;
    font-size: var(--small);
  }
  .path {
    font-family: var(--mono);
    font-size: 12.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  pre {
    flex: 1;
    margin: 0;
    padding: 4px 20px 24px;
    overflow: auto;
    font: 400 12.5px / 1.6 var(--mono);
    tab-size: 4;
  }
  .cut {
    margin: 0;
    padding: 8px 20px;
    border-top: 1px solid var(--line);
    font-size: var(--small);
  }
  .empty {
    padding: 32px 24px;
    max-width: 52ch;
  }
  .empty p {
    margin: 0 0 6px;
  }
</style>
