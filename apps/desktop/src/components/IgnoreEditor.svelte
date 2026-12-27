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

  // A native modal dialog: keeps Tab inside, closes on Esc and gives focus back afterwards.
  let dialog = $state<HTMLDialogElement | undefined>();
  let saved = "";

  function dismiss(e?: Event) {
    if (text === saved) return onClose();
    e?.preventDefault();
    failure = "You have unsaved changes. Save them, or press Cancel to drop them.";
  }

  onMount(async () => {
    dialog?.showModal();
    try {
      text = saved = (await load()).text;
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

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog class="dialog" bind:this={dialog} oncancel={dismiss} onclose={onClose} onclick={(e) => e.target === dialog && dismiss()} aria-labelledby="ignore-title">
  <div class="body">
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
</dialog>

<style>
  .dialog::backdrop {
    background: rgb(15 18 30 / 0.3);
  }
  .dialog {
    width: min(560px, calc(100% - 32px));
    max-height: calc(100vh - 32px);
    overflow: auto;
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line);
    border-radius: 14px;
    padding: 0;
    box-shadow: 0 16px 48px rgb(15 18 30 / 0.2);
  }
  .body {
    padding: 20px;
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
