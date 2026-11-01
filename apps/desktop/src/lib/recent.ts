// Recently opened project folders, newest first.

export const MAX_RECENT = 8;
const KEY = "snapshot:recent";

export function addRecent(list: string[], root: string): string[] {
  return [root, ...list.filter((r) => r !== root)].slice(0, MAX_RECENT);
}

export function loadRecent(): string[] {
  try {
    const list = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(list) ? list.filter((r) => typeof r === "string") : [];
  } catch {
    return [];
  }
}

export function saveRecent(list: string[]): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    // Storage blocked: the list just isn't remembered.
  }
}
