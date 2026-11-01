// One snapshot-server for the whole window, started on first use and again after it dies.
import { Rpc } from "./rpc";
import type { Transport } from "./transport";

export interface Engine {
  get(): Promise<Rpc>;
}

/** `onDead` fires once per server that stops; the next `get()` starts a fresh one. */
export function engine(start: () => Promise<Transport> | Transport, onDead: (reason: string) => void): Engine {
  // The in-flight promise is shared, so callers racing a slow first launch get the same server.
  let current: Promise<Rpc> | null = null;
  return {
    get() {
      if (!current) {
        const connecting = (async () => Rpc.connect(await start()))();
        current = connecting;
        connecting.then(
          (rpc) =>
            rpc.onExit((reason) => {
              if (current !== connecting) return;
              current = null;
              onDead(reason);
            }),
          () => {
            if (current === connecting) current = null;
          },
        );
      }
      return current;
    },
  };
}
