<script lang="ts">
  let { recent, canPick, onOpen, onPick }: {
    recent: string[];
    canPick: boolean;
    onOpen: (path: string) => void;
    onPick: () => void;
  } = $props();

  let typed = $state("");
  const name = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
</script>

<div class="welcome">
  <div class="intro">
    <h1>Pack a project for an AI chat</h1>
    <p class="muted">Pick the files, see what they cost in tokens, and get one clean file to paste. Secrets like <code>.env</code> are never included.</p>
  </div>

  <div class="drop">
    <p class="drop-title">Drop a project folder here</p>
    {#if canPick}
      <button class="primary" onclick={onPick}>Open folder</button>
      <p class="muted small">or press Ctrl+O</p>
    {:else}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          if (typed.trim()) onOpen(typed.trim());
        }}
      >
        <label class="visually-hidden" for="path">Project folder path</label>
        <input id="path" type="text" placeholder="C:\path\to\project" bind:value={typed} />
        <button class="primary" type="submit">Open</button>
      </form>
    {/if}
  </div>

  {#if recent.length}
    <div class="recent">
      <h2>Recent</h2>
      <ul>
        {#each recent as path (path)}
          <li>
            <button class="quiet" onclick={() => onOpen(path)} title={path}>
              <span class="rname">{name(path)}</span>
              <span class="rpath muted">{path}</span>
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<style>
  .welcome {
    max-width: 640px;
    margin: 0 auto;
    padding: 72px 24px 32px;
    display: flex;
    flex-direction: column;
    gap: 32px;
  }
  h1 {
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.01em;
    margin: 0 0 8px;
  }
  .intro p {
    margin: 0;
    max-width: 52ch;
  }
  code {
    font-family: var(--mono);
    font-size: 0.92em;
  }
  .drop {
    border: 1.5px dashed var(--line);
    border-radius: 14px;
    padding: 40px 24px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
    background: var(--surface);
  }
  .drop-title {
    margin: 0;
    font-size: 16px;
    font-weight: 500;
  }
  .small {
    margin: 0;
    font-size: var(--small);
  }
  form {
    display: flex;
    gap: 8px;
    width: 100%;
  }
  form input {
    flex: 1;
    font-family: var(--mono);
    font-size: 13px;
  }
  h2 {
    font-size: 14px;
    font-weight: 600;
    margin: 0 0 6px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li button {
    width: 100%;
    display: flex;
    align-items: baseline;
    gap: 12px;
    text-align: left;
    padding: 8px 10px;
  }
  .rname {
    font-weight: 500;
  }
  .rpath {
    font-size: var(--small);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
