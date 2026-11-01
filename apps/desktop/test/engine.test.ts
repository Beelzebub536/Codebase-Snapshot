import { expect, test } from "vitest";
import { engine } from "../src/lib/engine";
import type { Transport } from "../src/lib/transport";

/** A transport that answers `initialize` and can be killed. */
function fakeServer() {
  let onLine: (l: string) => void = () => {};
  let onExit: (r: string) => void = () => {};
  const transport: Transport = {
    send: (line) => {
      const msg = JSON.parse(line);
      if (msg.method === "initialize") queueMicrotask(() => onLine(JSON.stringify({ id: msg.id, result: {} })));
    },
    onLine: (cb) => (onLine = cb),
    onExit: (cb) => (onExit = cb),
    close: () => {},
  };
  return { transport, kill: (reason: string) => onExit(reason) };
}

test("concurrent callers share one server", async () => {
  let started = 0;
  const e = engine(async () => {
    started++;
    await new Promise((r) => setTimeout(r, 20)); // a slow first launch
    return fakeServer().transport;
  }, () => {});
  const [a, b] = await Promise.all([e.get(), e.get()]);
  expect(started).toBe(1);
  expect(a).toBe(b);
});

test("a dead server is reported once and the next call starts a new one", async () => {
  const servers: ReturnType<typeof fakeServer>[] = [];
  const deaths: string[] = [];
  const e = engine(() => {
    const s = fakeServer();
    servers.push(s);
    return s.transport;
  }, (r) => deaths.push(r));
  const first = await e.get();
  servers[0].kill("crashed");
  expect(deaths).toEqual(["crashed"]);
  const second = await e.get();
  expect(second).not.toBe(first);
  expect(servers.length).toBe(2);
});
