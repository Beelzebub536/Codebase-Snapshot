import { describe, expect, test } from "vitest";
import { Rpc, RpcError } from "../src/lib/rpc";
import type { Transport } from "../src/lib/transport";

/** In-memory transport: records what the client sends, lets the test play the server. */
class FakeTransport implements Transport {
  sent: any[] = [];
  private lines: ((l: string) => void)[] = [];
  private exits: ((r: string) => void)[] = [];
  send(line: string) {
    this.sent.push(JSON.parse(line));
  }
  onLine(cb: (l: string) => void) {
    this.lines.push(cb);
  }
  onExit(cb: (r: string) => void) {
    this.exits.push(cb);
  }
  close() {}
  emit(msg: object) {
    for (const cb of this.lines) cb(JSON.stringify(msg));
  }
  exit(reason: string) {
    for (const cb of this.exits) cb(reason);
  }
}

describe("Rpc", () => {
  test("request resolves by id, in any order", async () => {
    const t = new FakeTransport();
    const rpc = Rpc.attach(t);
    const a = rpc.request("children", { path: "" });
    const b = rpc.request("count", {});
    t.emit({ id: t.sent[1].id, result: "B" });
    t.emit({ id: t.sent[0].id, result: "A" });
    expect(await a).toBe("A");
    expect(await b).toBe("B");
    expect(t.sent[0]).toMatchObject({ jsonrpc: "2.0", method: "children", params: { path: "" } });
  });

  test("error rejects with its code", async () => {
    const t = new FakeTransport();
    const rpc = Rpc.attach(t);
    const r = rpc.request("nope", {});
    t.emit({ id: t.sent[0].id, error: { code: -32601, message: "unknown method" } });
    await expect(r).rejects.toSatisfy((e: unknown) => e instanceof RpcError && e.code === -32601);
  });

  test("notifications reach every handler until it unsubscribes", () => {
    const t = new FakeTransport();
    const rpc = Rpc.attach(t);
    const seen: number[] = [];
    const off = rpc.on("progress", (p) => seen.push(p.done));
    rpc.on("progress", (p) => seen.push(p.done * 10));
    t.emit({ method: "progress", params: { done: 1 } });
    off();
    t.emit({ method: "progress", params: { done: 2 } });
    expect(seen).toEqual([1, 10, 20]);
  });

  test("transport exit rejects pending and later requests and fires onExit", async () => {
    const t = new FakeTransport();
    const rpc = Rpc.attach(t);
    let reason = "";
    rpc.onExit((r) => (reason = r));
    const pending = rpc.request("count", {});
    t.exit("snapshot-server exited (code 1)");
    await expect(pending).rejects.toThrow(/exited/);
    await expect(rpc.request("models", {})).rejects.toThrow(/exited/);
    expect(reason).toMatch(/exited/);
  });

  test("connect performs the initialize handshake", async () => {
    const t = new FakeTransport();
    const connecting = Rpc.connect(t);
    expect(t.sent[0]).toMatchObject({ method: "initialize", params: { protocolVersion: 1 } });
    t.emit({ id: t.sent[0].id, result: { protocolVersion: 1 } });
    await expect(connecting).resolves.toBeInstanceOf(Rpc);
  });
});
