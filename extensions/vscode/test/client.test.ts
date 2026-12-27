import { test } from "node:test";
import * as assert from "node:assert/strict";
import { spawn } from "node:child_process";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import { RpcError, SnapshotClient, resolveServerPath } from "../src/client";

const exe = process.platform === "win32" ? "snapshot-server.exe" : "snapshot-server";
const server = process.env.SNAPSHOT_SERVER ?? path.resolve(__dirname, "../../../../target/debug", exe);

function fixture(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "snapshot-ext-"));
  fs.mkdirSync(path.join(dir, "src"));
  fs.writeFileSync(path.join(dir, "src", "a.rs"), "fn a() {}\n");
  return dir;
}

test("initialize and children", async () => {
  const client = await SnapshotClient.start(server, () => {});
  try {
    const nodes = await client.request<{ name: string; state: string }[]>("children", {
      root: fixture(),
      path: "",
      settings: {},
    });
    assert.deepEqual(nodes.map((n) => [n.name, n.state]), [["src", "checked"]]);
  } finally {
    client.dispose();
  }
});

test("error response rejects with RpcError", async () => {
  const client = await SnapshotClient.start(server, () => {});
  try {
    await assert.rejects(client.request("nope", {}), (e: unknown) => e instanceof RpcError && e.code === -32601);
  } finally {
    client.dispose();
  }
});

test("process exit rejects pending requests", async () => {
  // A stand-in server that exits on the first message without answering.
  const proc = spawn(process.execPath, ["-e", "process.stdin.once('data', () => process.exit(3))"]);
  const client = SnapshotClient.attach(proc, () => {});
  await assert.rejects(client.request("count", {}), /exited/);
});

test("progress notifications reach handlers", async () => {
  const client = await SnapshotClient.start(server, () => {});
  try {
    const seen: unknown[] = [];
    const other: unknown[] = [];
    client.onNotification("progress", (p) => seen.push(p));
    const off = client.onNotification("progress", (p) => other.push(p));
    const dir = fixture();
    await client.request("generate", { root: dir, settings: {} });
    assert.ok(seen.length > 0);
    assert.equal(other.length, seen.length); // two runs at once: a second handler must not replace the first
    off();
    await client.request("generate", { root: dir, settings: {} });
    assert.ok(seen.length > other.length);
    assert.ok(fs.existsSync(path.join(dir, "codebase_snapshot.md")));
  } finally {
    client.dispose();
  }
});

test("missing binary message names the path it looked for", () => {
  const r = resolveServerPath(undefined, "/ext", "win32", () => false);
  assert.ok("error" in r && r.error.includes(path.join("/ext", "bin", "snapshot-server.exe")));
  const ok = resolveServerPath("C:/custom/server.exe", "/ext", "win32", (p) => p === "C:/custom/server.exe");
  assert.deepEqual(ok, { path: "C:/custom/server.exe" });
});

test("requests after the server exited reject at once and onExit fires", { timeout: 5000 }, async () => {
  const proc = spawn(process.execPath, ["-e", "process.stdin.once('data', () => process.exit(3))"]);
  const client = SnapshotClient.attach(proc, () => {});
  let exited = false;
  client.onExit(() => (exited = true));
  await assert.rejects(client.request("count", {}), /exited/);
  assert.ok(exited);
  await assert.rejects(client.request("models", {}), /exited/);
});
