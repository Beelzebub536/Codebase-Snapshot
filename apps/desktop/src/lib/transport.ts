// Line transports to snapshot-server: the bundled sidecar in the app, or the Vite dev bridge in a browser.
import { Command } from "@tauri-apps/plugin-shell";

export interface Transport {
  send(line: string): void;
  onLine(cb: (line: string) => void): void;
  onExit(cb: (reason: string) => void): void;
  close(): void;
}

export const inTauri = (): boolean => "__TAURI_INTERNALS__" in window;

/** The snapshot-server binary shipped inside the app (tauri.conf.json `externalBin`). */
export async function sidecarTransport(): Promise<Transport> {
  const lines: ((l: string) => void)[] = [];
  const exits: ((r: string) => void)[] = [];
  const cmd = Command.sidecar("binaries/snapshot-server");
  cmd.stdout.on("data", (chunk) => {
    for (const line of chunk.split("\n")) if (line.trim()) lines.forEach((cb) => cb(line));
  });
  cmd.stderr.on("data", (line) => console.warn("[snapshot-server]", line));
  cmd.on("close", (d) => exits.forEach((cb) => cb(`snapshot-server exited (code ${d.code})`)));
  cmd.on("error", (e) => exits.forEach((cb) => cb(`snapshot-server failed: ${e}`)));
  const child = await cmd.spawn();
  return {
    send: (line) => void child.write(line + "\n"),
    onLine: (cb) => lines.push(cb),
    onExit: (cb) => exits.push(cb),
    close: () => void child.kill(),
  };
}

/** Development in a plain browser: vite.config.ts relays lines to a snapshot-server it runs. */
export function devTransport(): Transport {
  const hot = import.meta.hot;
  if (!hot) throw new Error("not running under the Vite dev server");
  return {
    send: (line) => hot.send("snapshot:send", line),
    onLine: (cb) => hot.on("snapshot:line", cb),
    onExit: (cb) => hot.on("snapshot:exit", cb),
    close: () => {},
  };
}
