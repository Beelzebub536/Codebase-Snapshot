// "Snapshot" tree: one folder level at a time from the server, with checkboxes and exclusion reasons.
import * as path from "node:path";
import * as vscode from "vscode";

export interface Node {
  root: string;
  /** Relative to `root`, '/'-separated; "" = the workspace folder itself. */
  path: string;
  name: string;
  isDir: boolean;
  state: "checked" | "unchecked" | "partial";
  reason?: string;
}

/** Supplies children from the server; set by the extension. */
export type ChildrenSource = (root: string, dir: string) => Promise<Node[]>;

export class SnapshotTree implements vscode.TreeDataProvider<Node> {
  private readonly changed = new vscode.EventEmitter<Node | undefined>();
  readonly onDidChangeTreeData = this.changed.event;

  constructor(private readonly children: ChildrenSource) {}

  refresh(): void {
    this.changed.fire(undefined);
  }

  getTreeItem(n: Node): vscode.TreeItem {
    const item = new vscode.TreeItem(
      n.name,
      n.isDir ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.None,
    );
    item.id = `${n.root}::${n.path}`;
    item.resourceUri = vscode.Uri.file(path.join(n.root, n.path));
    // VS Code checkboxes have two states: a partial folder shows unchecked with "partial".
    // A workspace-folder node (multi-root) has no checkbox: select inside it instead.
    if (n.path !== "") {
      item.checkboxState =
        n.state === "checked" ? vscode.TreeItemCheckboxState.Checked : vscode.TreeItemCheckboxState.Unchecked;
    }
    item.description = n.reason ?? (n.state === "partial" ? "partial" : undefined);
    item.tooltip = `${n.path || n.name}: ${n.state === "checked" ? "included" : n.state}${n.reason ? `\n${n.reason}` : ""}`;
    item.contextValue = n.isDir ? "snapshotDir" : "snapshotFile";
    if (!n.isDir) {
      item.command = { command: "vscode.open", title: "Open", arguments: [item.resourceUri] };
    }
    return item;
  }

  async getChildren(n?: Node): Promise<Node[]> {
    const folders = vscode.workspace.workspaceFolders ?? [];
    if (n) return this.children(n.root, n.path);
    if (folders.length === 1) return this.children(folders[0].uri.fsPath, "");
    // Multi-root: one top node per workspace folder.
    return folders.map((f) => ({ root: f.uri.fsPath, path: "", name: f.name, isDir: true, state: "checked" }));
  }
}
