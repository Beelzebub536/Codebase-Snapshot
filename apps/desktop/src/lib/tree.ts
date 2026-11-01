// Tree rows for the virtualized file list. Nodes come from the server one folder at a time.

export interface TreeNode {
  path: string;
  name: string;
  isDir: boolean;
  state: "checked" | "unchecked" | "partial";
  reason?: string;
  /** Binary, symlink or unreadable: no choice can include it. */
  locked?: boolean;
}

export interface Row {
  node: TreeNode;
  depth: number;
  expanded: boolean;
}

/** Depth-first rows for every node whose parent folders are all expanded and loaded. */
export function flatten(roots: TreeNode[], children: Map<string, TreeNode[]>, expanded: Set<string>): Row[] {
  const rows: Row[] = [];
  const walk = (nodes: TreeNode[], depth: number) => {
    for (const node of nodes) {
      const open = node.isDir && expanded.has(node.path);
      rows.push({ node, depth, expanded: open });
      if (open) walk(children.get(node.path) ?? [], depth + 1);
    }
  };
  walk(roots, 0);
  return rows;
}

/** Rows to render for a fixed-height list: the visible ones plus `overscan` on each side. */
export function windowOf(
  total: number,
  scrollTop: number,
  viewport: number,
  rowHeight: number,
  overscan = 6,
): { start: number; end: number } {
  const first = Math.floor(scrollTop / rowHeight);
  const start = Math.max(0, Math.min(first, total) - overscan);
  const end = Math.min(total, first + Math.ceil(viewport / rowHeight) + overscan);
  return { start: Math.min(start, end), end };
}

/** The server's reason, in words for this window: no CLI backticks, user choices said plainly. */
export function reasonText(node: TreeNode): string | undefined {
  const reason = node.reason?.replaceAll("`", "");
  if (!reason) return undefined;
  const m = /^user override on (.+?)(?: \(rule: (.+)\))?$/.exec(reason);
  if (!m) return reason;
  const [, key, rule] = m;
  if (node.state !== "unchecked") return rule ? `added by you, normally ${rule}` : undefined;
  return key === node.path ? "unchecked by you" : "in a folder you unchecked";
}

/** Files worth flagging: more than 5% of the snapshot, in projects big enough for that to mean something. */
export function heavyFiles(heaviest: { path: string; tokens: number }[], total: number, files: number): Set<string> {
  if (files <= 10) return new Set();
  return new Set(heaviest.filter((h) => h.tokens > total * 0.05).map((h) => h.path));
}
