<script lang="ts">
  import { reasonText, windowOf, type Row, type TreeNode } from "../lib/tree";
  import { short } from "../lib/types";

  let {
    rows,
    query,
    searching,
    fileTokens,
    heavy,
    selected,
    note,
    onSearch,
    onToggle,
    onExpand,
    onSelect,
    onDismissNote,
  }: {
    rows: Row[];
    query: string;
    searching: boolean;
    fileTokens: Record<string, number>;
    heavy: Set<string>;
    selected: string | null;
    note: string | null;
    onSearch: (q: string) => void;
    onToggle: (node: TreeNode, checked: boolean) => void;
    onExpand: (node: TreeNode, open: boolean) => void;
    onSelect: (path: string) => void;
    onDismissNote: () => void;
  } = $props();

  const ROW = 30;
  let scroller = $state<HTMLDivElement | undefined>();
  let scrollTop = $state(0);
  let viewport = $state(600);
  let active = $state(0);

  const view = $derived(windowOf(rows.length, scrollTop, viewport, ROW));
  const visible = $derived(rows.slice(view.start, view.end));
  const rowId = (i: number) => `row-${i}`;

  // Keep the keyboard cursor on a real row when the list changes.
  $effect(() => {
    if (active >= rows.length) active = Math.max(0, rows.length - 1);
  });

  function setIndeterminate(el: HTMLInputElement, partial: boolean) {
    el.indeterminate = partial;
    return { update: (p: boolean) => (el.indeterminate = p) };
  }

  function reveal(i: number) {
    if (!scroller) return;
    const top = i * ROW;
    if (top < scroller.scrollTop) scroller.scrollTop = top;
    else if (top + ROW > scroller.scrollTop + viewport) scroller.scrollTop = top + ROW - viewport;
  }

  function move(i: number) {
    active = Math.max(0, Math.min(rows.length - 1, i));
    reveal(active);
  }

  function onKey(e: KeyboardEvent) {
    const row = rows[active];
    if (!row) return;
    const { node } = row;
    switch (e.key) {
      case "ArrowDown":
        move(active + 1);
        break;
      case "ArrowUp":
        move(active - 1);
        break;
      case "Home":
        move(0);
        break;
      case "End":
        move(rows.length - 1);
        break;
      case "ArrowRight":
        if (node.isDir && !row.expanded) onExpand(node, true);
        else if (row.expanded) move(active + 1);
        break;
      case "ArrowLeft":
        if (row.expanded) onExpand(node, false);
        else {
          // to the parent folder
          for (let i = active - 1; i >= 0; i--) if (rows[i].depth < row.depth) return move(i);
        }
        break;
      case " ":
        if (!node.locked) onToggle(node, node.state !== "checked");
        break;
      case "Enter":
        if (node.isDir) onExpand(node, !row.expanded);
        else onSelect(node.path);
        break;
      default:
        return;
    }
    e.preventDefault();
  }

  function parentPath(path: string): string {
    const i = path.lastIndexOf("/");
    return i < 0 ? "" : path.slice(0, i);
  }
</script>

<div class="tree">
  <div class="search">
    <svg viewBox="0 0 20 20" width="15" height="15" aria-hidden="true"><circle cx="8.5" cy="8.5" r="5.5" fill="none" stroke="currentColor" stroke-width="1.6" /><path d="m13 13 4 4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
    <label class="visually-hidden" for="search">Search files</label>
    <input id="search" type="search" placeholder="Search files" value={query} oninput={(e) => onSearch(e.currentTarget.value)} />
  </div>

  {#if note}
    <div class="note" role="status">
      <span>{note}</span>
      <button class="quiet" onclick={onDismissNote} aria-label="Dismiss">×</button>
    </div>
  {/if}

  <div
    class="rows"
    bind:this={scroller}
    bind:clientHeight={viewport}
    onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
    role="tree"
    aria-label="Project files"
    aria-multiselectable="false"
    tabindex="0"
    aria-activedescendant={rows.length ? rowId(active) : undefined}
    onkeydown={onKey}
  >
    {#if rows.length === 0}
      <p class="empty muted">{searching ? `No files match “${query}”.` : "This folder has no files to show."}</p>
    {/if}
    <div class="spacer" style:height="{rows.length * ROW}px">
      {#each visible as row, k (row.node.path)}
        {@const i = view.start + k}
        {@const node = row.node}
        {@const tokens = fileTokens[node.path]}
        {@const why = reasonText(node)}
        <!-- Rows take no focus: the tree container keeps it and points at the row with aria-activedescendant. -->
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <div
          id={rowId(i)}
          class="row"
          class:active={i === active}
          class:selected={node.path === selected}
          class:excluded={node.state === "unchecked"}
          style:top="{i * ROW}px"
          style:padding-left="{10 + row.depth * 18}px"
          role="treeitem"
          aria-level={row.depth + 1}
          aria-checked={node.state === "partial" ? "mixed" : node.state === "checked"}
          aria-expanded={node.isDir ? row.expanded : undefined}
          aria-selected={node.path === selected}
          onclick={() => {
            active = i;
            // Focus stays on the tree itself: rows come and go as the list scrolls.
            scroller?.focus();
            if (node.isDir) onExpand(node, !row.expanded);
            else onSelect(node.path);
          }}
          onkeydown={() => {}}
        >
          {#each { length: row.depth } as _, d}
            <span class="guide" style:left="{19 + d * 18}px"></span>
          {/each}
          <span class="twisty" aria-hidden="true">
            {#if node.isDir}
              <svg viewBox="0 0 12 12" width="10" height="10" class:open={row.expanded}><path d="M4.5 2.5 8 6l-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
            {/if}
          </span>
          <input
            type="checkbox"
            tabindex="-1"
            checked={node.state === "checked"}
            disabled={node.locked}
            use:setIndeterminate={node.state === "partial"}
            aria-label="Include {node.name}"
            onclick={(e) => {
              e.stopPropagation();
              // The box follows the engine's answer: a refused click must not leave it looking checked.
              e.preventDefault();
              onToggle(node, e.currentTarget.checked);
            }}
          />
          <span class="label">
            <span class="name">{node.isDir ? `${node.name}/` : node.name}</span>
            {#if searching && parentPath(node.path)}
              <span class="where muted">{parentPath(node.path)}</span>
            {/if}
          </span>
          {#if why}
            <span class="reason" title={why}>{why}</span>
          {:else if node.state === "partial"}
            <span class="reason">partly included</span>
          {:else if tokens !== undefined}
            <span class="tokens" class:heavy={heavy.has(node.path)} title="{tokens} tokens">
              {#if heavy.has(node.path)}<span class="dot" aria-label="one of the largest files"></span>{/if}
              {short(tokens)}
            </span>
          {/if}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .tree {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 12px 12px 8px;
    padding: 0 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--muted);
  }
  .search:focus-within {
    box-shadow: var(--focus);
  }
  .search input {
    flex: 1;
    border: none;
    background: transparent;
    padding: 7px 0;
    color: var(--ink);
  }
  .search input:focus-visible {
    box-shadow: none;
  }
  .note {
    margin: 0 12px 8px;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--accent-soft);
    font-size: var(--small);
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  .note button {
    padding: 0 6px;
  }
  .rows {
    flex: 1;
    overflow: auto;
    position: relative;
    padding-bottom: 8px;
  }
  .rows:focus-visible {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .spacer {
    position: relative;
  }
  .empty {
    padding: 16px;
    margin: 0;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 30px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-right: 12px;
    cursor: default;
    user-select: none;
  }
  .row:hover {
    background: var(--hover);
  }
  .row.selected {
    background: var(--accent-soft);
  }
  .rows:focus .row.active {
    background: var(--hover);
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .guide {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--line);
  }
  .twisty {
    width: 12px;
    flex: none;
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .twisty svg {
    transition: transform 120ms ease;
  }
  .twisty svg.open {
    transform: rotate(90deg);
  }
  .label {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    overflow: hidden;
  }
  .name,
  .where {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .where {
    font-size: var(--small);
  }
  .excluded .name {
    color: var(--muted);
  }
  .reason {
    flex: none;
    max-width: 50%;
    font-size: var(--small);
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tokens {
    flex: none;
    font-size: var(--small);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tokens.heavy {
    color: var(--ink);
    font-weight: 500;
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }
</style>
