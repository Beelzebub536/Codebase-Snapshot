// Tree rows for the virtualized file list. Nodes come from the server one folder at a time.

export interface TreeNode {
  path: string;
  name: string;
  isDir: boolean;
  state: "checked" | "unchecked" | "partial";
  reason?: string;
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
