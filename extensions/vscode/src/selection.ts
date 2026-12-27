// User overrides: path -> include/exclude. The nearest override on a path wins (same rule as the core).

export type Overrides = Readonly<Record<string, "include" | "exclude">>;

/**
 * Checking or unchecking `path` decides it and everything below it. `reason` is the server's reason for the item:
 * checking something no rule or parent folder excludes just forgets the user's choice, because a stored "include"
 * would also force the file into "changed files" and "open tabs" snapshots.
 */
export function toggle(overrides: Overrides, path: string, checked: boolean, reason?: string | null): Overrides {
  const next: Record<string, "include" | "exclude"> = {};
  for (const [key, value] of Object.entries(overrides)) {
    if (key !== path && !key.startsWith(path + "/")) next[key] = value;
  }
  const ruledOut = !!reason && (!reason.startsWith("user override") || reason.includes("(rule: "));
  if (checked && !ruledOut && !parentExcluded(next, path)) return next;
  next[path] = checked ? "include" : "exclude";
  return next;
}

/** The nearest override on a folder above `path` is an exclude. */
function parentExcluded(overrides: Overrides, path: string): boolean {
  for (let i = path.lastIndexOf("/"); i > 0; i = path.lastIndexOf("/", i - 1)) {
    const o = overrides[path.slice(0, i)];
    if (o) return o === "exclude";
  }
  return false;
}
