// User overrides: path -> include/exclude. The nearest override on a path wins (same rule as the core).

export type Overrides = Readonly<Record<string, "include" | "exclude">>;

/** Checking or unchecking `path` decides it and everything below it. */
export function toggle(overrides: Overrides, path: string, checked: boolean): Overrides {
  const next: Record<string, "include" | "exclude"> = {};
  for (const [key, value] of Object.entries(overrides)) {
    if (key !== path && !key.startsWith(path + "/")) next[key] = value;
  }
  next[path] = checked ? "include" : "exclude";
  return next;
}
