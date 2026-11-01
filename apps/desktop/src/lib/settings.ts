// Per-project options and checkbox overrides, kept in the browser storage of the app window.
// Losing them only resets the selection; the project's own .snapshot.toml still applies.
import type { Overrides } from "../../../../extensions/vscode/src/selection";

export interface ProjectState {
  /** Same keys as the VS Code settings (format, model, keepComments, ...), see layerFromSettings. */
  options: Record<string, unknown>;
  overrides: Overrides;
}

interface KeyValue {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

const key = (root: string) => `snapshot:project:${root}`;

export function loadProject(root: string, store: KeyValue = localStorage): ProjectState {
  try {
    const raw = JSON.parse(store.getItem(key(root)) ?? "null");
    return { options: raw?.options ?? {}, overrides: raw?.overrides ?? {} };
  } catch {
    return { options: {}, overrides: {} };
  }
}

export function saveProject(root: string, state: ProjectState, store: KeyValue = localStorage): void {
  try {
    store.setItem(key(root), JSON.stringify(state));
  } catch {
    // Storage blocked: the selection lasts until the window closes.
  }
}
