// JSON-RPC client for snapshot-server (docs/protocol.md) over any Transport.
import type { Transport } from "./transport";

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

export class Rpc {
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();
  private readonly handlers = new Map<string, Set<(params: any) => void>>();
  private readonly exitHandlers: ((reason: string) => void)[] = [];
  private exitError: Error | undefined;

  private constructor(private readonly transport: Transport) {
    transport.onLine((line) => this.onLine(line));
    transport.onExit((reason) => this.close(reason));
  }

  /** Wraps a transport and completes the `initialize` handshake. */
  static async connect(transport: Transport): Promise<Rpc> {
    const rpc = Rpc.attach(transport);
    await rpc.request("initialize", { protocolVersion: PROTOCOL_VERSION });
    return rpc;
  }

  /** Wraps a transport without the handshake. */
  static attach(transport: Transport): Rpc {
    return new Rpc(transport);
  }

  request<T>(method: string, params: object): Promise<T> {
    return this.send<T>(method, params).result;
  }

  /** Like `request`, but also returns the id (for `cancel` and matching progress). */
  send<T>(method: string, params: object): { id: number; result: Promise<T> } {
    const id = this.nextId++;
    if (this.exitError) return { id, result: Promise.reject(this.exitError) };
    const result = new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
      this.transport.send(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    });
    return { id, result };
  }

  /** Subscribes to a notification; returns the unsubscribe function. */
  on(method: string, handler: (params: any) => void): () => void {
    let set = this.handlers.get(method);
    if (!set) this.handlers.set(method, (set = new Set()));
    set.add(handler);
    return () => set.delete(handler);
  }

  onExit(handler: (reason: string) => void): void {
    this.exitHandlers.push(handler);
  }

  dispose(): void {
    this.transport.close();
  }

  private onLine(line: string): void {
    let msg: any;
    try {
      msg = JSON.parse(line);
    } catch {
      console.warn("unreadable message from snapshot-server:", line);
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
    }
  }

  private close(reason: string): void {
    if (this.exitError) return;
    this.exitError = new Error(reason);
    for (const p of this.pending.values()) p.reject(this.exitError);
    this.pending.clear();
    for (const h of this.exitHandlers) h(reason);
  }
}
