// Desktop services, with plain-browser fallbacks for development (npm run dev).
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { inTauri } from "./transport";

/** A folder chosen by the user, or null. In a browser there is no folder dialog: the caller asks for a path. */
export async function pickFolder(): Promise<string | null> {
  if (!inTauri()) return null;
  const chosen = await open({ directory: true, multiple: false, title: "Open a project folder" });
  return typeof chosen === "string" ? chosen : null;
}

export async function pickSaveFile(defaultPath: string): Promise<string | null> {
  if (!inTauri()) return null;
  return save({ defaultPath, title: "Save snapshot as" });
}

export async function copyText(text: string): Promise<void> {
  if (inTauri()) await writeText(text);
  else await navigator.clipboard.writeText(text);
}

export const canOpenFiles = inTauri;

export async function openFile(path: string): Promise<void> {
  await openPath(path);
}

export async function showInFolder(path: string): Promise<void> {
  await revealItemInDir(path);
}

/** Calls `cb` with the first folder dropped on the window (app only). */
export async function onFolderDrop(cb: (path: string) => void, onHover: (over: boolean) => void): Promise<void> {
  if (!inTauri()) return;
  await getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type === "over" || e.payload.type === "enter") onHover(true);
    else if (e.payload.type === "leave") onHover(false);
    else if (e.payload.type === "drop") {
      onHover(false);
      if (e.payload.paths[0]) cb(e.payload.paths[0]);
    }
  });
}
