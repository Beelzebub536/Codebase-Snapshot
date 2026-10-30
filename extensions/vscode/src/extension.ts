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
      await setOverrides(node.root, toggle(overrides(node.root), node.path, checked));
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
      const rel = path.relative(folder.uri.fsPath, u.fsPath).split(path.sep).join("/");
      await setOverrides(folder.uri.fsPath, toggle(overrides(folder.uri.fsPath), rel, checked));
    }
    changed();
  };

  context.subscriptions.push(
    log,
    view,
    status,
    vscode.commands.registerCommand("snapshot.generate", pick((root) => generate(root, {}, false))),
    vscode.commands.registerCommand("snapshot.generateAndCopy", pick((root) => generate(root, {}, true))),
    vscode.commands.registerCommand("snapshot.generateChanged", pick((root) => generate(root, { git: "changed" }, false))),
    vscode.commands.registerCommand("snapshot.generateOpenTabs", pick((root) => generate(root, { only: openTabs(root) }, false))),
    vscode.commands.registerCommand("snapshot.include", onUris(true)),
    vscode.commands.registerCommand("snapshot.exclude", onUris(false)),
    vscode.commands.registerCommand("snapshot.resetSelection", async () => {
      for (const f of vscode.workspace.workspaceFolders ?? []) await setOverrides(f.uri.fsPath, {});
      changed();
    }),
    vscode.commands.registerCommand("snapshot.refresh", async () => {
      for (const f of vscode.workspace.workspaceFolders ?? []) await call("refresh", { root: f.uri.fsPath }).catch(showError);
      changed();
    }),
    vscode.commands.registerCommand("snapshot.chooseModel", pick(chooseModel)),
    vscode.workspace.onDidChangeConfiguration((e) => e.affectsConfiguration("snapshot") && changed()),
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
    client =
      "error" in found
        ? Promise.reject(new Error(found.error))
        : SnapshotClient.start(found.path, (line) => log.appendLine(line)).then((c) => {
            c.onExit(() => (client = undefined)); // a crashed server is restarted on the next call
            return c;
          });
    client.catch(() => (client = undefined));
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
    .map((p) => path.relative(root, p).split(path.sep).join("/"));
}

async function generate(root: string, mode: Mode, copy: boolean): Promise<void> {
  const summary = await vscode.window.withProgress(
    { location: vscode.ProgressLocation.Notification, title: "Snapshot", cancellable: true },
    async (progress, token) => {
      const c = await server();
      const job = c.send<Summary>("generate", { root, settings: settings(root, mode) });
      let last = 0;
      c.onNotification("progress", (p: { requestId: number; done: number; total: number }) => {
        if (p.requestId !== job.id || p.total === 0) return;
        const pct = (p.done * 100) / p.total;
        progress.report({ message: `${p.done} / ${p.total} files`, increment: pct - last });
        last = pct;
      });
      token.onCancellationRequested(() => void c.request("cancel", { requestId: job.id }));
      return job.result;
    },
  );
  const doc = await vscode.workspace.openTextDocument(summary.output);
  await vscode.window.showTextDocument(doc, { preview: false });
  if (copy) await vscode.env.clipboard.writeText(doc.getText());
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

async function updateStatus(status: vscode.StatusBarItem): Promise<void> {
  const root = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  if (!root) return status.hide();
  try {
    const s = await call<Summary>("count", { root, settings: settings(root) });
    status.text = `$(symbol-numeric) ${tokens(s)}`;
    status.show();
  } catch (e) {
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
  vscode.window.showErrorMessage(`Snapshot: ${e instanceof Error ? e.message : String(e)}`);
}
