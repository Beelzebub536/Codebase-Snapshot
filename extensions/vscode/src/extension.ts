// Activation, commands, status bar. Presentation only: every decision comes from snapshot-server.
import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import { SnapshotClient, resolveServerPath } from "./client";
import { Overrides, toggle } from "./selection";
import { layerFromSettings } from "./settings";
import { Node, SnapshotTree } from "./tree";

interface Summary {
  output: string;
  files: number;
  tokens: number;
  exact: boolean;
  model: string;
  contextWindow: number;
  percent: number;
  warnings: { path: string; message: string }[];
}

type Mode = { git?: "changed"; only?: string[] };

let client: Promise<SnapshotClient> | undefined;
let log: vscode.OutputChannel;
let state: vscode.Memento;
let extensionPath: string;

export function activate(context: vscode.ExtensionContext): void {
  log = vscode.window.createOutputChannel("Snapshot");
  state = context.workspaceState;
  extensionPath = context.extensionPath;
  const tree = new SnapshotTree(async (root, dir) => {
    const nodes = await call<Omit<Node, "root">[]>("children", { root, path: dir, settings: settings(root) });
    return nodes.map((n) => ({ ...n, root }));
  });
  // Manual: the server computes folder and file states; VS Code's own cascade would turn one unchecked file
  // into an excluded folder.
  const view = vscode.window.createTreeView("snapshot.files", {
    treeDataProvider: tree,
    showCollapseAll: true,
    manageCheckboxStateManually: true,
  });

  const status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);
  status.command = "snapshot.generate";
  status.tooltip = "Snapshot: click to generate";
  let timer: NodeJS.Timeout | undefined;
  const changed = () => {
    tree.refresh();
    clearTimeout(timer);
    timer = setTimeout(() => updateStatus(status), 500);
  };
  const refresh = async () => {
    for (const f of vscode.workspace.workspaceFolders ?? []) await call("refresh", { root: f.uri.fsPath }).catch(showError);
    changed();
  };
  // The server caches its scan: rescan soon after files change on disk, once per burst (a build, a git checkout).
  const watcher = vscode.workspace.createFileSystemWatcher("**/*");
  let rescan: NodeJS.Timeout | undefined;
  const onDisk = (uri: vscode.Uri) => {
    if (/[\\/](\.git|node_modules)[\\/]|codebase_snapshot\./.test(uri.fsPath)) return;
    clearTimeout(rescan);
    rescan = setTimeout(refresh, 1000);
  };
  watcher.onDidCreate(onDisk);
  watcher.onDidChange(onDisk);
  watcher.onDidDelete(onDisk);

  view.onDidChangeCheckboxState(async (e) => {
    for (const [node, box] of e.items) {
      const checked = box === vscode.TreeItemCheckboxState.Checked;
      // A folder pruned by a rule (node_modules, .git, ...) was never scanned, so checking it cannot add files.
      if (checked && node.isDir && node.reason && !node.reason.startsWith("user override")) {
        vscode.window.showInformationMessage(
          `${node.path} is excluded by a rule: ${node.reason}. Change that rule (.gitignore, .snapshotignore or snapshot settings) to include it.`,
        );
        continue;
      }
      await setOverrides(node.root, toggle(overrides(node.root), node.path, checked, node.reason));
    }
    changed();
  });

  const pick = (fn: (root: string, ...rest: any[]) => Promise<void>) => async (...args: any[]) => {
    const root = await chooseFolder();
    if (root) await fn(root, ...args).catch(showError);
  };
  const onUris = (checked: boolean) => async (uri?: vscode.Uri, uris?: vscode.Uri[]) => {
    for (const u of uris ?? (uri ? [uri] : [])) {
      const folder = vscode.workspace.getWorkspaceFolder(u);
      if (!folder) continue;
      const root = folder.uri.fsPath;
      const rel = path.relative(root, u.fsPath).split(path.sep).join("/");
      if (!rel) continue; // the project folder itself has no checkbox
      const explain = () => call<{ included: boolean; reason?: string }>("explain", { root, path: rel, settings: settings(root) });
      try {
        const before = await explain();
        await setOverrides(root, toggle(overrides(root), rel, checked, before.reason));
        // Some files stay out whatever the user picks (binaries, inside an ignored folder): say why.
        const e = checked ? await explain() : before;
        if (checked && !e.included) vscode.window.showInformationMessage(`${rel} stays out of the snapshot: ${e.reason ?? "excluded"}.`);
      } catch (e) {
        showError(e);
      }
    }
    changed();
  };

  context.subscriptions.push(
    log,
    watcher,
    view,
    status,
    vscode.commands.registerCommand("snapshot.generate", pick((root) => generate(root, {}, false))),
    vscode.commands.registerCommand("snapshot.generateAndCopy", pick((root) => generate(root, {}, true))),
    vscode.commands.registerCommand("snapshot.generateChanged", pick((root) => generate(root, { git: "changed" }, false))),
    vscode.commands.registerCommand("snapshot.generateOpenTabs", pick(async (root) => {
      const only = openTabs(root);
      if (only.length) await generate(root, { only }, false);
      else vscode.window.showWarningMessage("Snapshot: no files from this folder are open in tabs.");
    })),
    vscode.commands.registerCommand("snapshot.include", onUris(true)),
    vscode.commands.registerCommand("snapshot.exclude", onUris(false)),
    vscode.commands.registerCommand("snapshot.resetSelection", async () => {
      for (const f of vscode.workspace.workspaceFolders ?? []) await setOverrides(f.uri.fsPath, {});
      changed();
    }),
    vscode.commands.registerCommand("snapshot.refresh", refresh),
    vscode.commands.registerCommand("snapshot.chooseModel", pick(chooseModel)),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("snapshot.serverPath")) {
        void client?.then((c) => c.dispose(), () => {});
        client = undefined;
      }
      if (e.affectsConfiguration("snapshot")) changed();
    }),
    { dispose: () => void client?.then((c) => c.dispose()) },
  );
  void updateStatus(status);
}

export function deactivate(): void {
  void client?.then((c) => c.dispose());
}

/** Starts the server on first use; a failed start is retried on the next call. */
function server(): Promise<SnapshotClient> {
  if (!client) {
    const setting = vscode.workspace.getConfiguration("snapshot").get<string | null>("serverPath");
    const found = resolveServerPath(setting, extensionPath, process.platform, fs.existsSync);
    const started: Promise<SnapshotClient> =
      "error" in found
        ? Promise.reject(new Error(found.error))
        : SnapshotClient.start(found.path, (line) => log.appendLine(line)).then((c) => {
            c.onExit(() => client === started && (client = undefined)); // a crashed server is restarted on the next call
            return c;
          });
    client = started;
    started.catch(() => client === started && (client = undefined));
  }
  return client;
}

async function call<T>(method: string, params: object): Promise<T> {
  return (await server()).request<T>(method, params);
}

function settings(root: string, mode: Mode = {}): object {
  const config = vscode.workspace.getConfiguration("snapshot", vscode.Uri.file(root));
  return { layer: layerFromSettings((k) => config.get(k) ?? null), overrides: overrides(root), ...mode };
}

function overrides(root: string): Overrides {
  return state.get<Overrides>(`overrides:${root}`) ?? {};
}

async function setOverrides(root: string, value: Overrides): Promise<void> {
  await state.update(`overrides:${root}`, value);
}

async function chooseFolder(): Promise<string | undefined> {
  const folders = vscode.workspace.workspaceFolders ?? [];
  if (folders.length === 0) {
    vscode.window.showWarningMessage("Snapshot needs an open folder.");
    return undefined;
  }
  if (folders.length === 1) return folders[0].uri.fsPath;
  const active = vscode.window.activeTextEditor && vscode.workspace.getWorkspaceFolder(vscode.window.activeTextEditor.document.uri);
  const chosen = await vscode.window.showWorkspaceFolderPick({ placeHolder: "Snapshot which folder?" });
  return (chosen ?? active)?.uri.fsPath;
}

function openTabs(root: string): string[] {
  return vscode.window.tabGroups.all
    .flatMap((g) => g.tabs)
    .map((t) => (t.input instanceof vscode.TabInputText ? t.input.uri.fsPath : undefined))
    .filter((p): p is string => !!p && !path.relative(root, p).startsWith(".."))
    .map((p) => path.relative(root, p).split(path.sep).join("/"))
    .filter((p) => !p.startsWith("codebase_snapshot.")); // our own output, usually open after a run
}

async function generate(root: string, mode: Mode, copy: boolean): Promise<void> {
  const summary = await vscode.window.withProgress(
    { location: vscode.ProgressLocation.Notification, title: "Snapshot", cancellable: true },
    async (progress, token) => {
      const c = await server();
      const job = c.send<Summary>("generate", { root, settings: settings(root, mode) });
      let last = 0;
      const off = c.onNotification("progress", (p: { requestId: number; done: number; total: number }) => {
        if (p.requestId !== job.id || p.total === 0) return;
        const pct = (p.done * 100) / p.total;
        progress.report({ message: `${p.done} / ${p.total} files`, increment: pct - last });
        last = pct;
      });
      token.onCancellationRequested(() => void c.request("cancel", { requestId: job.id }));
      return job.result.finally(off);
    },
  );
  if (summary.files === 0) {
    vscode.window.showWarningMessage("Snapshot: no files matched, so the snapshot is empty. Check the boxes in the Snapshot view.");
    return;
  }
  if (copy) await vscode.env.clipboard.writeText(await fs.promises.readFile(summary.output, "utf8"));
  try {
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(summary.output), { preview: false });
  } catch {
    // VS Code refuses to open files over 50 MB; the snapshot is still on disk.
    vscode.window.showWarningMessage(`Snapshot written to ${summary.output}, but it is too large to open here.`);
  }
  for (const w of summary.warnings) log.appendLine(`warning: ${w.path}: ${w.message}`);
  const message = `Snapshot: ${summary.files} files, ${tokens(summary)}${copy ? " (copied)" : ""}`;
  if (summary.warnings.length === 0) {
    vscode.window.showInformationMessage(message);
  } else if ((await vscode.window.showWarningMessage(`${message}; ${summary.warnings.length} warnings`, "Show")) === "Show") {
    log.show();
  }
}

async function chooseModel(root: string): Promise<void> {
  const names = await call<string[]>("models", { root, settings: settings(root) });
  const chosen = await vscode.window.showQuickPick(names, { placeHolder: "Model for token counts" });
  if (chosen) await vscode.workspace.getConfiguration("snapshot").update("model", chosen);
}

let countJob: number | undefined;
async function updateStatus(status: vscode.StatusBarItem): Promise<void> {
  const root = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  if (!root) return status.hide();
  let id: number | undefined;
  try {
    const c = await server();
    if (countJob !== undefined) void c.request("cancel", { requestId: countJob }).catch(() => {});
    const job = c.send<Summary>("count", { root, settings: settings(root) });
    id = countJob = job.id;
    const s = await job.result;
    if (countJob !== id) return;
    status.text = `$(symbol-numeric) ${tokens(s)}`;
    status.tooltip = `Snapshot of ${path.basename(root)}: click to generate`;
    status.show();
  } catch (e) {
    if (id !== undefined && countJob !== id) return; // replaced by a newer count
    status.text = "$(warning) Snapshot";
    status.tooltip = String(e instanceof Error ? e.message : e);
    status.show();
  }
}

function tokens(s: Summary): string {
  const n = s.tokens >= 1000 ? `${(s.tokens / 1000).toFixed(1)}k` : String(s.tokens);
  return `${s.exact ? "" : "~"}${n} tokens · ${s.percent.toFixed(1)}% of ${s.model}`;
}

function showError(e: unknown): void {
  if (e instanceof Error && e.message === "cancelled") return; // the user pressed Cancel
  vscode.window.showErrorMessage(`Snapshot: ${e instanceof Error ? e.message : String(e)}`);
}
