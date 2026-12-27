<script lang="ts">
  let { options, profiles, onChange, onEditIgnore, onClose }: {
    options: Record<string, unknown>;
    profiles: string[];
    onChange: (key: string, value: unknown) => void;
    onEditIgnore: () => void;
    onClose: () => void;
  } = $props();

  // `null` = not set here, so .snapshot.toml or the built-in default decides.
  const toggles: [key: string, label: string, hint: string, fallback: boolean][] = [
    ["keepComments", "Keep comments", "Comments are removed by default.", false],
    ["stripDocstrings", "Remove Python docstrings", "", false],
    ["lineNumbers", "Show original line numbers", "", false],
    ["tree", "Folder tree at the top", "", true],
    ["whatChanged", "“What changed” notes after each file", "Markdown only.", false],
    ["includeHidden", "Include dot-files", "Like .github and .editorconfig. Secrets stay out either way.", true],
    ["useIgnoreFiles", "Follow .gitignore and .snapshotignore", "", true],
  ];
  const value = (key: string, fallback: boolean) => (typeof options[key] === "boolean" ? (options[key] as boolean) : fallback);

  // A native modal dialog: keeps Tab inside, closes on Esc and gives focus back afterwards.
  let dialog = $state<HTMLDialogElement | undefined>();
  $effect(() => dialog?.showModal());
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog class="sheet" bind:this={dialog} onclose={onClose} onclick={(e) => e.target === dialog && onClose()} aria-labelledby="options-title">
  <div class="body">
  <header>
    <h2 id="options-title">Options</h2>
    <button class="quiet" onclick={onClose} aria-label="Close options">×</button>
  </header>

  <section>
    {#each toggles as [key, label, hint, fallback] (key)}
      <label class="check">
        <input type="checkbox" checked={value(key, fallback)} onchange={(e) => onChange(key, e.currentTarget.checked)} />
        <span>
          {label}
          {#if hint}<span class="hint muted">{hint}</span>{/if}
        </span>
      </label>
    {/each}
  </section>

  <section class="fields">
    <label>
      <span>Blank lines</span>
      <select value={String(options.blankLines ?? "collapse")} onchange={(e) => onChange("blankLines", e.currentTarget.value)}>
        <option value="collapse">Collapse runs to one</option>
        <option value="keep">Keep as they are</option>
        <option value="remove">Remove all</option>
      </select>
    </label>
    <label>
      <span>Skip files larger than</span>
      <span class="inline">
        <input
          type="number"
          min="0"
          value={options.maxSizeKb ?? 200}
          onchange={(e) => onChange("maxSizeKb", e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}
        />
        <span class="muted">KB (0 means no limit)</span>
      </span>
    </label>
    {#if profiles.length}
      <label>
        <span>Profile</span>
        <select value={String(options.profile ?? "")} onchange={(e) => onChange("profile", e.currentTarget.value || null)}>
          <option value="">None</option>
          {#each profiles as p (p)}
            <option value={p}>{p}</option>
          {/each}
        </select>
      </label>
    {/if}
  </section>

  <section>
    <button onclick={onEditIgnore}>Edit .snapshotignore…</button>
    <p class="hint muted">Rules for this project, in .gitignore syntax. They take priority over .gitignore.</p>
  </section>
  </div>
</dialog>

<style>
  .sheet::backdrop {
    background: rgb(15 18 30 / 0.25);
  }
  .sheet {
    position: fixed;
    inset: 0 0 0 auto;
    margin: 0;
    width: min(400px, 100%);
    height: 100%;
    max-height: none;
    background: var(--surface);
    color: inherit;
    border: none;
    border-left: 1px solid var(--line);
    padding: 0;
    overflow: auto;
    animation: slide 160ms ease-out;
  }
  .body {
    padding: 16px 20px;
  }
  @keyframes slide {
    from {
      transform: translateX(24px);
      opacity: 0;
    }
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
  }
  section {
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  section:last-child {
    border-bottom: none;
  }
  .check {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    cursor: pointer;
  }
  .check input {
    margin-top: 3px;
  }
  .hint {
    display: block;
    font-size: var(--small);
  }
  .fields label {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .inline {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .inline input {
    width: 96px;
  }
</style>
