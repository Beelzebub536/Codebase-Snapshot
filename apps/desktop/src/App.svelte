<script lang="ts">
  // App state and every call to snapshot-server. Components below only display and report.
  import { onMount } from "svelte";
  import { engine } from "./lib/engine";
  import { devTransport, inTauri, sidecarTransport } from "./lib/transport";
  import { flatten, heavyFiles, reasonText, type TreeNode } from "./lib/tree";
  import { addRecent, loadRecent, saveRecent } from "./lib/recent";
  import { loadProject, saveProject, type ProjectState } from "./lib/settings";
  import { copyText, onFolderDrop, openFile, pickFolder, pickSaveFile } from "./lib/platform";
  import { layerFromSettings } from "../../../extensions/vscode/src/settings";
  import { toggle as toggleOverride } from "../../../extensions/vscode/src/selection";
  import Welcome from "./components/Welcome.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import Tree from "./components/Tree.svelte";
  import Preview from "./components/Preview.svelte";
  import ActionBar from "./components/ActionBar.svelte";
  import Options from "./components/Options.svelte";
  import IgnoreEditor from "./components/IgnoreEditor.svelte";
  import type { Summary, PreviewData, Job } from "./lib/types";

  let engineError = $state<string | null>(null);
  let error = $state<string | null>(null);

  let recent = $state<string[]>(loadRecent());
  let root = $state<string | null>(null);
  let project = $state<ProjectState>({ options: {}, overrides: {} });
  let changedOnly = $state(false);

  let roots = $state<TreeNode[]>([]);
  let children = $state<Map<string, TreeNode[]>>(new Map());
  let expanded = $state<Set<string>>(new Set());
  let query = $state("");
  let found = $state<TreeNode[] | null>(null);
  let note = $state<string | null>(null);

  let selected = $state<string | null>(null);
  let preview = $state<PreviewData | null>(null);
  let count = $state<Summary | null>(null);
  let models = $state<string[]>([]);
  let profiles = $state<string[]>([]);

  let job = $state<Job | null>(null);
  let result = $state<Summary | null>(null);
  let resultAction = $state<"open" | "copy" | "save">("open");
  let optionsOpen = $state(false);
  let ignoreOpen = $state(false);
  let dropping = $state(false);
  let theme = $state<"system" | "light" | "dark">(savedTheme());

  const rows = $derived(found ? found.map((node) => ({ node, depth: 0, expanded: false })) : flatten(roots, children, expanded));
  const heavy = $derived(count ? heavyFiles(count.heaviest, count.tokens, count.files) : new Set<string>());
  const projectName = $derived(root ? root.split(/[\\/]/).filter(Boolean).pop() ?? root : "");

  $effect(() => {
    if (theme === "system") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem("snapshot:theme", theme);
    } catch {
      // storage blocked: the theme resets next time
    }
  });

  function savedTheme(): "system" | "light" | "dark" {
    try {
      const t = localStorage.getItem("snapshot:theme");
      return t === "light" || t === "dark" ? t : "system";
    } catch {
      return "system";
    }
  }

  function settingsOf(p: ProjectState): object {
    const o = p.options;
    return {
      layer: layerFromSettings((k) => o[k] ?? null),
      overrides: p.overrides,
      ...(o.profile ? { profile: o.profile } : {}),
      ...(changedOnly ? { git: "changed" } : {}),
    };
  }

  const settings = () => settingsOf(project);

  const server = engine(
    () => (inTauri() ? sidecarTransport() : devTransport()),
    (reason) => {
      engineError = reason;
      job = null;
    },
  );

  async function connect() {
    const r = await server.get();
    engineError = null;
    return r;
  }

  async function call<T>(method: string, params: object): Promise<T> {
    return (await connect()).request<T>(method, params);
  }

  function fail(e: unknown) {
    error = e instanceof Error ? e.message : String(e);
  }

  async function openProject(path: string) {
    const saved = loadProject(path);
    // Git mode is per visit: a non-git folder must still open after a git one.
    changedOnly = false;
    try {
      // Files may have changed since this project was last open.
      await call("refresh", { root: path });
      // Fetch first: a bad path fails here and the current project stays open.
      const nodes = await call<TreeNode[]>("children", { root: path, path: "", settings: settingsOf(saved) });
      cancel(); // a snapshot still being made belongs to the project we are leaving
      root = path;
      project = saved;
      recent = addRecent(recent, path);
      saveRecent(recent);
      roots = nodes;
      children = new Map();
      expanded = new Set();
      query = "";
      found = null;
      selected = null;
      preview = null;
      result = null;
      error = null;
      void call<string[]>("models", { root: path, settings: settings() }).then((m) => (models = m));
      void call<string[]>("profiles", { root: path }).then((p) => (profiles = p));
      refreshCount();
    } catch (e) {
      fail(e);
    }
  }

  /** After any change: reload what is on screen, then the token count. */
  async function reload() {
    if (!root) return;
    saveProject(root, project);
    try {
      roots = await call<TreeNode[]>("children", { root, path: "", settings: settings() });
      const next = new Map<string, TreeNode[]>();
      for (const dir of expanded) {
        next.set(dir, await call<TreeNode[]>("children", { root, path: dir, settings: settings() }));
      }
      children = next;
      if (query) await search(query);
      if (selected) await loadPreview(selected);
    } catch (e) {
      fail(e);
    }
    refreshCount();
  }

  let countJob: number | null = null;
  async function refreshCount() {
    if (!root) return;
    const r = await connect();
    if (countJob !== null) void r.request("cancel", { requestId: countJob });
    const { id, result: done } = r.send<Summary>("count", { root, settings: settings() });
    countJob = id;
    try {
      const s = await done;
      if (countJob === id) count = s;
    } catch {
      // superseded by a newer count, or the engine stopped (shown separately)
    } finally {
      if (countJob === id) countJob = null;
    }
  }

  async function expand(node: TreeNode, open: boolean) {
    const next = new Set(expanded);
    if (open) next.add(node.path);
    else next.delete(node.path);
    expanded = next;
    if (open && !children.has(node.path) && root) {
      try {
        const kids = await call<TreeNode[]>("children", { root, path: node.path, settings: settings() });
        children = new Map(children).set(node.path, kids);
      } catch (e) {
        fail(e);
      }
    }
  }

  function toggle(node: TreeNode, checked: boolean) {
    // A folder pruned by a rule was never scanned: checking it could not add anything.
    if (checked && node.isDir && node.reason && !node.reason.startsWith("user override")) {
      note = `${node.path} is skipped by a rule (${node.reason}). Change that rule, or edit .snapshotignore in Options, to include it.`;
      return;
    }
    note = null;
    project.overrides = toggleOverride(project.overrides, node.path, checked, node.reason);
    void reload();
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function onSearch(q: string) {
    query = q;
    clearTimeout(searchTimer);
    if (!q.trim()) {
      found = null;
      return;
    }
    searchTimer = setTimeout(() => void search(q), 150);
  }

  async function search(q: string) {
    if (!root) return;
    try {
      const nodes = await call<TreeNode[]>("find", { root, query: q.trim(), settings: settings() });
      if (query === q) found = nodes;
    } catch (e) {
      fail(e);
    }
  }

  async function loadPreview(path: string) {
    selected = path;
    if (!root) return;
    try {
      preview = { path, ...(await call<Omit<PreviewData, "path">>("preview", { root, path, settings: settings() })) };
    } catch (e) {
      preview = { path, included: false, reason: e instanceof Error ? e.message : String(e) };
    }
  }

  function setOption(key: string, value: unknown) {
    const options = { ...project.options };
    if (value === null || value === "" || value === undefined) delete options[key];
    else options[key] = value;
    project.options = options;
    void reload();
  }

  async function generate(action: "open" | "copy" | "save") {
    if (!root || job) return;
    let output: string | undefined;
    if (action === "save") {
      const ext = String(project.options.format ?? "md");
      const chosen = await pickSaveFile(`${root}/codebase_snapshot.${ext}`);
      if (!chosen) return;
      output = chosen;
    }
    try {
      const r = await connect();
      const { id, result: done } = r.send<Summary>("generate", {
        root,
        settings: settings(),
        ...(output ? { output } : {}),
        text: action === "copy",
      });
      job = { id, done: 0, total: 0 };
      const off = r.on("progress", (p) => {
        if (p.requestId === id && job) job = { id, done: p.done, total: p.total };
      });
      try {
        const summary = await done;
        // Report success only once the clipboard took it: never "copied" next to an error.
        if (action === "copy" && summary.text) await copyText(summary.text);
        result = summary;
        resultAction = action;
        if (action === "open" && summary.output && inTauri()) await openFile(summary.output);
      } finally {
        off();
        job = null;
      }
    } catch (e) {
      // A dead engine has its own banner.
      if (!engineError && !(e instanceof Error && e.message === "cancelled")) fail(e);
    }
  }

  function cancel() {
    if (!job) return;
    const requestId = job.id;
    void server.get().then((r) => r.request("cancel", { requestId }));
  }

  async function chooseFolder() {
    const path = await pickFolder();
    if (path) await openProject(path);
  }

  function onKey(e: KeyboardEvent) {
    if (document.querySelector("dialog[open]")) return; // the dialog has the keyboard
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === "o") {
      e.preventDefault();
      void chooseFolder();
    } else if (mod && e.key === "Enter" && root) {
      e.preventDefault();
      void generate("open");
    } else if (mod && e.shiftKey && e.key.toLowerCase() === "c" && root) {
      e.preventDefault();
      void generate("copy");
    } else if (mod && e.key.toLowerCase() === "f" && root) {
      e.preventDefault();
      document.getElementById("search")?.focus();
    } else if (e.key === "Escape") {
      cancel();
    }
  }

  // Coming back to the window (e.g. from an editor): rescan, so new and deleted files show up.
  async function rescan() {
    if (!root || job) return;
    try {
      await call("refresh", { root });
      await reload();
    } catch (e) {
      fail(e);
    }
  }

  onMount(() => {
    window.addEventListener("focus", () => void rescan());
    void onFolderDrop((path) => void openProject(path), (over) => (dropping = over));
    void connect().catch((e) => (engineError = String(e instanceof Error ? e.message : e)));
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="app" class:dropping>
  {#if engineError}
    <div class="banner danger" role="alert">
      <span>The snapshot engine stopped: {engineError}</span>
      <button onclick={() => void connect().then(reload).catch(fail)}>Restart engine</button>
    </div>
  {/if}
  {#if error}
    <div class="banner" role="alert">
      <span>{error}</span>
      <button class="quiet" onclick={() => (error = null)}>Dismiss</button>
    </div>
  {/if}

  {#if !root}
    <Welcome {recent} canPick={inTauri()} onOpen={openProject} onPick={chooseFolder} />
  {:else}
    <Toolbar
      name={projectName}
      path={root}
      {recent}
      {count}
      {theme}
      onOpen={openProject}
      onPick={chooseFolder}
      onTheme={(t) => (theme = t)}
    />
    <main class="panes">
      <section class="tree-pane" aria-label="Files">
        <Tree
          {rows}
          {query}
          searching={found !== null}
          fileTokens={count?.fileTokens ?? {}}
          {heavy}
          {selected}
          {note}
          onSearch={onSearch}
          onToggle={toggle}
          onExpand={expand}
          onSelect={loadPreview}
          onDismissNote={() => (note = null)}
        />
      </section>
      <section class="preview-pane" aria-label="Preview">
        <Preview data={preview} tokens={preview ? count?.fileTokens[preview.path] : undefined} reason={preview ? reasonText({ path: preview.path, name: "", isDir: false, state: preview.included ? "checked" : "unchecked", reason: preview.reason }) : undefined} />
      </section>
    </main>
    <ActionBar
      format={String(project.options.format ?? "md")}
      model={String(project.options.model ?? count?.model ?? "gpt-4o")}
      {models}
      {changedOnly}
      {job}
      {result}
      {resultAction}
      onFormat={(f) => setOption("format", f)}
      onModel={(m) => setOption("model", m)}
      onChangedOnly={(v) => {
        changedOnly = v;
        void reload();
      }}
      onOptions={() => (optionsOpen = true)}
      onGenerate={generate}
      onCancel={cancel}
      onDismissResult={() => (result = null)}
    />
    {#if optionsOpen}
      <Options
        options={project.options}
        {profiles}
        onChange={setOption}
        onEditIgnore={() => (ignoreOpen = true)}
        onClose={() => (optionsOpen = false)}
      />
    {/if}
    {#if ignoreOpen}
      <IgnoreEditor
        load={() => call<{ text: string }>("ignoreFile", { root })}
        save={async (text) => {
          await call("saveIgnoreFile", { root, text });
          ignoreOpen = false;
          await reload();
        }}
        onClose={() => (ignoreOpen = false)}
      />
    {/if}
  {/if}
</div>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .app.dropping {
    box-shadow: inset 0 0 0 3px var(--accent);
  }
  .panes {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(320px, 2fr) 3fr;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
  }
  .tree-pane {
    min-height: 0;
    border-right: 1px solid var(--line);
    background: var(--surface);
  }
  .preview-pane {
    min-height: 0;
    min-width: 0;
  }
  .banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 16px;
    background: var(--accent-soft);
  }
  .banner.danger {
    color: var(--danger);
  }
</style>
