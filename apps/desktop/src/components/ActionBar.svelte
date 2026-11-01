<script lang="ts">
  import { canOpenFiles, openFile, showInFolder } from "../lib/platform";
  import { grouped, type Job, type Summary } from "../lib/types";

  let {
    format,
    model,
    models,
    changedOnly,
    job,
    result,
    resultAction,
    onFormat,
    onModel,
    onChangedOnly,
    onOptions,
    onGenerate,
    onCancel,
    onDismissResult,
  }: {
    format: string;
    model: string;
    models: string[];
    changedOnly: boolean;
    job: Job | null;
    result: Summary | null;
    resultAction: "open" | "copy" | "save";
    onFormat: (f: string) => void;
    onModel: (m: string) => void;
    onChangedOnly: (v: boolean) => void;
    onOptions: () => void;
    onGenerate: (action: "open" | "copy" | "save") => void;
    onCancel: () => void;
    onDismissResult: () => void;
  } = $props();

  const formats = [
    ["md", "Markdown"],
    ["xml", "XML"],
    ["txt", "Plain text"],
    ["json", "JSON"],
  ];
  let showWarnings = $state(false);
  const pct = $derived(job && job.total ? Math.round((job.done * 100) / job.total) : 0);
  const done = { open: "Snapshot written", copy: "Snapshot copied", save: "Snapshot saved" };
</script>

{#if result && !job}
  <div class="result" role="status">
    <span class="what"><strong>{done[resultAction]}</strong> <span class="muted">{result.files} files, {grouped(result.tokens)} tokens ({result.percent.toFixed(1)}% of {result.model})</span></span>
    {#if result.warnings.length}
      <button class="quiet warn" onclick={() => (showWarnings = !showWarnings)}>
        {result.warnings.length} {result.warnings.length === 1 ? "warning" : "warnings"}
      </button>
    {/if}
    <span class="spacer"></span>
    {#if result.output && canOpenFiles()}
      <button class="quiet" onclick={() => openFile(result.output!)}>Open</button>
      <button class="quiet" onclick={() => showInFolder(result.output!)}>Show in folder</button>
    {/if}
    <button class="quiet" onclick={onDismissResult} aria-label="Dismiss">×</button>
  </div>
  {#if showWarnings}
    <ul class="warnings">
      {#each result.warnings as w (w.path + w.message)}
        <li><span class="wpath">{w.path}</span> <span class="muted">{w.message}</span></li>
      {/each}
    </ul>
  {/if}
{/if}

<footer class="bar">
  <label>
    <span class="visually-hidden">Output format</span>
    <select value={format} onchange={(e) => onFormat(e.currentTarget.value)}>
      {#each formats as [value, label] (value)}
        <option {value}>{label}</option>
      {/each}
    </select>
  </label>
  <label>
    <span class="visually-hidden">Model for token counts</span>
    <select value={model} onchange={(e) => onModel(e.currentTarget.value)}>
      {#each models.length ? models : [model] as m (m)}
        <option value={m}>{m}</option>
      {/each}
    </select>
  </label>
  <label class="switch">
    <input type="checkbox" checked={changedOnly} onchange={(e) => onChangedOnly(e.currentTarget.checked)} />
    <span>Changed files only</span>
  </label>
  <button class="quiet" onclick={onOptions}>Options</button>

  <span class="spacer"></span>

  {#if job}
    <div class="progress" role="progressbar" aria-label="Generating" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct}>
      <div class="track"><div class="fill" style:width="{pct}%"></div></div>
      <span class="muted">{job.total ? `${job.done} of ${job.total} files` : "Starting…"}</span>
    </div>
    <button onclick={onCancel}>Cancel</button>
  {:else}
    <button class="quiet" onclick={() => onGenerate("copy")} title="Ctrl+Shift+C">Copy</button>
    {#if canOpenFiles()}
      <button class="quiet" onclick={() => onGenerate("save")}>Save as…</button>
    {/if}
    <button class="primary" onclick={() => onGenerate("open")} title="Ctrl+Enter">Generate</button>
  {/if}
</footer>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    background: var(--paper);
  }
  .spacer {
    flex: 1;
  }
  .switch {
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px;
    cursor: pointer;
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: var(--small);
  }
  .track {
    width: 160px;
    height: 6px;
    border-radius: 3px;
    background: var(--line);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--accent);
    transition: width 200ms ease;
  }
  .result {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 16px;
    background: var(--accent-soft);
  }
  .what {
    font-size: 13px;
  }
  .warn {
    color: var(--warn);
  }
  .warnings {
    margin: 0;
    padding: 8px 16px 8px 32px;
    max-height: 140px;
    overflow: auto;
    font-size: var(--small);
    background: var(--surface);
    border-top: 1px solid var(--line);
  }
  .wpath {
    font-family: var(--mono);
  }
</style>
