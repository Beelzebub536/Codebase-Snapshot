<script lang="ts">
  import { onMount, tick } from "svelte";

  let { load, save, onClose }: {
    load: () => Promise<{ text: string }>;
    save: (text: string) => Promise<void>;
    onClose: () => void;
  } = $props();

  let text = $state("");
  let loading = $state(true);
  let saving = $state(false);
  let failure = $state<string | null>(null);
  let area = $state<HTMLTextAreaElement | undefined>();

  onMount(async () => {
    try {
      text = (await load()).text;
    } catch (e) {
      failure = e instanceof Error ? e.message : String(e);
    }
    loading = false;
    await tick(); // the textarea is enabled only after this render
    area?.focus();
  });

  async function submit() {
    saving = true;
    failure = null;
    try {
      await save(text);
    } catch (e) {
      failure = e instanceof Error ? e.message : String(e);
    }
    saving = false;
  }
</script>

<div class="scrim" onclick={onClose} aria-hidden="true"></div>
<div class="dialog" role="dialog" aria-modal="true" aria-labelledby="ignore-title">
  <h2 id="ignore-title">.snapshotignore</h2>
  <p class="muted">One pattern per line, like <code>*.snap</code> or <code>docs/drafts/</code>. Start a line with <code>!</code> to bring a file back. Lines starting with <code>#</code> are notes.</p>
  <label class="visually-hidden" for="ignore-text">Patterns</label>
  <textarea id="ignore-text" bind:this={area} bind:value={text} disabled={loading} spellcheck="false" rows="10"></textarea>
  {#if failure}<p class="error" role="alert">{failure}</p>{/if}
  <div class="actions">
    <button class="quiet" onclick={onClose}>Cancel</button>
    <button class="primary" onclick={submit} disabled={loading || saving}>{saving ? "Saving…" : "Save rules"}</button>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(15 18 30 / 0.3);
    z-index: 30;
  }
  .dialog {
    position: fixed;
    z-index: 31;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(560px, calc(100% - 32px));
    max-height: calc(100vh - 32px);
    overflow: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 14px;
    padding: 20px;
    box-shadow: 0 16px 48px rgb(15 18 30 / 0.2);
  }
  h2 {
    margin: 0 0 6px;
    font: 600 16px var(--mono);
  }
  p {
    margin: 0 0 12px;
    font-size: var(--small);
  }
  code {
    font-family: var(--mono);
  }
  textarea {
    width: 100%;
    font: 400 13px / 1.6 var(--mono);
    resize: vertical;
  }
  .error {
    color: var(--danger);
    margin-top: 8px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
  }
</style>
