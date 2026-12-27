// JSON-RPC client for snapshot-server (docs/protocol.md). No vscode import, so it can be tested with plain node.
import { ChildProcess, spawn } from "node:child_process";
import * as path from "node:path";
import * as readline from "node:readline";

export const PROTOCOL_VERSION = 1;

export class RpcError extends Error {
  constructor(
    readonly code: number,
    message: string,
  ) {
    super(message);
  }
}

interface Pending {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
}

export class SnapshotClient {
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();
  private readonly handlers = new Map<string, Set<(params: any) => void>>();
  private readonly exitHandlers: (() => void)[] = [];
  private exitError: Error | undefined;

  private constructor(
    private readonly proc: ChildProcess,
    private readonly log: (line: string) => void,
  ) {
    readline.createInterface({ input: proc.stdout! }).on("line", (line) => this.onLine(line));
    proc.stderr?.on("data", (d) => log(String(d).trimEnd()));
    proc.on("exit", (code) => this.close(new Error(`snapshot-server exited (code ${code})`)));
    proc.on("error", (e) => this.close(e));
    // Writing to a dead server raises EPIPE on stdin; unhandled, it would crash the extension host.
    proc.stdin?.on("error", (e) => this.close(e));
  }

  /** Starts the server and completes the `initialize` handshake. */
  static async start(binary: string, log: (line: string) => void): Promise<SnapshotClient> {
    const client = SnapshotClient.attach(spawn(binary, [], { stdio: ["pipe", "pipe", "pipe"] }), log);
    await client.request("initialize", { protocolVersion: PROTOCOL_VERSION });
    return client;
  }

  /** Wraps an already-running process (no handshake). */
  static attach(proc: ChildProcess, log: (line: string) => void): SnapshotClient {
    return new SnapshotClient(proc, log);
  }

  request<T>(method: string, params: object): Promise<T> {
    return this.send<T>(method, params).result;
  }

  /** Like `request`, but also returns the request id (for `cancel`). */
  send<T>(method: string, params: object): { id: number; result: Promise<T> } {
    const id = this.nextId++;
    if (this.exitError) return { id, result: Promise.reject(this.exitError) };
    const result = new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
      this.proc.stdin!.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
    return { id, result };
  }

  /** Subscribes to a notification; returns the unsubscribe function. */
  onNotification(method: string, handler: (params: any) => void): () => void {
    const set = this.handlers.get(method) ?? new Set();
    this.handlers.set(method, set.add(handler));
    return () => set.delete(handler);
  }

  /** Called once when the server process ends (crash, kill, or after `dispose`). */
  onExit(handler: () => void): void {
    this.exitHandlers.push(handler);
  }

  /** Closing stdin makes the server exit. */
  dispose(): void {
    this.proc.stdin?.end();
  }

  private onLine(line: string): void {
    let msg: any;
    try {
      msg = JSON.parse(line);
    } catch {
      this.log(`unreadable message from server: ${line}`);
      return;
    }
    if (typeof msg.id === "number") {
      const p = this.pending.get(msg.id);
      if (!p) return;
      this.pending.delete(msg.id);
      if (msg.error) p.reject(new RpcError(msg.error.code, msg.error.message));
      else p.resolve(msg.result);
    } else if (typeof msg.method === "string") {
      for (const h of this.handlers.get(msg.method) ?? []) h(msg.params);
    } else if (msg.error) {
      this.log(`server error: ${msg.error.message}`);
    }
  }

  private close(error: Error): void {
    if (!this.exitError) {
      this.exitError = error;
      for (const h of this.exitHandlers) h();
    }
    this.failAll(error);
  }

  private failAll(error: Error): void {
    for (const p of this.pending.values()) p.reject(error);
    this.pending.clear();
  }
}

/** The configured server path, else the binary bundled in `<extension>/bin`. */
export function resolveServerPath(
  setting: string | null | undefined,
  extensionPath: string,
  platform: NodeJS.Platform,
  exists: (p: string) => boolean,
): { path: string } | { error: string } {
  const candidate = setting || path.join(extensionPath, "bin", platform === "win32" ? "snapshot-server.exe" : "snapshot-server");
  return exists(candidate)
    ? { path: candidate }
    : { error: `snapshot-server not found at ${candidate}. Set "snapshot.serverPath" or reinstall the extension.` };
}
