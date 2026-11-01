<script lang="ts">
  import { grouped, type Summary } from "../lib/types";

  let { name, path, recent, count, theme, onOpen, onPick, onTheme }: {
    name: string;
    path: string;
    recent: string[];
    count: Summary | null;
    theme: "system" | "light" | "dark";
    onOpen: (path: string) => void;
    onPick: () => void;
    onTheme: (t: "system" | "light" | "dark") => void;
  } = $props();

  let menuOpen = $state(false);
  const others = $derived(recent.filter((r) => r !== path));
  const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
  const fill = $derived(Math.min(100, count?.percent ?? 0));
  const level = $derived(!count ? "" : count.percent > 100 ? "over" : count.percent > 80 ? "near" : "");
  const next = { system: "light", light: "dark", dark: "system" } as const;
  const themeLabel = { system: "Theme: system", light: "Theme: light", dark: "Theme: dark" };
</script>

<header class="toolbar">
  <div class="project">
    <svg class="mark" viewBox="0 0 24 24" aria-hidden="true">
      <rect x="2" y="2" width="20" height="20" rx="5" fill="var(--accent)" />
      <rect x="7.5" y="6" width="9" height="12" rx="1.5" fill="var(--surface)" />
      <rect x="9.5" y="8.5" width="5" height="1.4" rx="0.7" fill="var(--accent)" />
      <rect x="9.5" y="11" width="5" height="1.4" rx="0.7" fill="var(--accent)" opacity="0.55" />
      <rect x="9.5" y="13.5" width="3" height="1.4" rx="0.7" fill="var(--accent)" opacity="0.55" />
    </svg>
    <div class="switcher">
      <button class="quiet name" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)} title={path}>
        {name}
        <svg viewBox="0 0 12 12" width="10" height="10" aria-hidden="true"><path d="M2.5 4.5 6 8l3.5-3.5" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
      </button>
      {#if menuOpen}
        <div class="menu" role="menu">
          {#each others as r (r)}
            <button role="menuitem" class="quiet" onclick={() => ((menuOpen = false), onOpen(r))} title={r}>{base(r)}</button>
          {/each}
          <button role="menuitem" class="quiet" onclick={() => ((menuOpen = false), onPick())}>Open another folder…</button>
        </div>
      {/if}
    </div>
  </div>

  <div class="gauge {level}" aria-live="polite">
    {#if count}
      <span class="tokens">{count.exact ? "" : "~"}{grouped(count.tokens)} tokens</span>
      <div
        class="bar"
        role="meter"
        aria-label="Share of the model's context window"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={Math.round(count.percent)}
      >
        <div class="fill" style:width="{fill}%"></div>
      </div>
      <span class="share muted">{count.percent.toFixed(1)}% of {count.model} context</span>
    {:else}
      <span class="muted">Counting tokens…</span>
    {/if}
  </div>

  <button class="quiet theme" onclick={() => onTheme(next[theme])} aria-label={themeLabel[theme]} title={themeLabel[theme]}>
    {#if theme === "dark"}
      <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><path d="M15 12.5A6 6 0 0 1 7.5 5a6 6 0 1 0 7.5 7.5Z" fill="currentColor" /></svg>
    {:else if theme === "light"}
      <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><circle cx="10" cy="10" r="3.5" fill="currentColor" /><path d="M10 2v2M10 16v2M2 10h2M16 10h2M4.3 4.3l1.4 1.4M14.3 14.3l1.4 1.4M4.3 15.7l1.4-1.4M14.3 5.7l1.4-1.4" stroke="currentColor" stroke-width="1.5" /></svg>
    {:else}
      <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><circle cx="10" cy="10" r="6.5" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="M10 3.5a6.5 6.5 0 0 1 0 13Z" fill="currentColor" /></svg>
    {/if}
  </button>
</header>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 10px 16px;
    background: var(--paper);
  }
  .project {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .mark {
    width: 22px;
    height: 22px;
    flex: none;
  }
  .switcher {
    position: relative;
  }
  .name {
    font-weight: 600;
    font-size: 15px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
  }
  .menu {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    z-index: 10;
    min-width: 240px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    box-shadow: 0 8px 24px rgb(20 24 40 / 0.12);
  }
  .menu button {
    text-align: left;
  }
  .gauge {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: var(--small);
  }
  .tokens {
    font-weight: 600;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .bar {
    width: 180px;
    height: 6px;
    border-radius: 3px;
    background: var(--line);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: 3px;
    background: var(--accent);
    transition: width 300ms ease;
  }
  .near .fill {
    background: var(--warn);
  }
  .over .fill {
    background: var(--danger);
  }
  .over .share,
  .over .tokens {
    color: var(--danger);
  }
  .theme {
    padding: 6px;
    display: grid;
    place-items: center;
  }
</style>
