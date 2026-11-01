import { spawn, type ChildProcess } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";
import { createInterface } from "node:readline";
import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

/**
 * Dev only: lets the UI run in a normal browser against the real engine. Spawns the debug
 * snapshot-server and relays JSON-RPC lines over Vite's websocket (see devTransport()).
 */
function snapshotDevBridge(): Plugin {
  const exe = resolve(__dirname, "../../target/debug", process.platform === "win32" ? "snapshot-server.exe" : "snapshot-server");
  return {
    name: "snapshot-dev-bridge",
    apply: "serve",
    configureServer(server) {
      let child: ChildProcess | undefined;
      const start = () => {
        if (!existsSync(exe)) {
          server.ws.send("snapshot:exit", `missing ${exe}: run \`cargo build -p snapshot-server\``);
          return undefined;
        }
        // Run a copy: Windows locks a running .exe, which would stop cargo from rebuilding the server.
        const copy = resolve(__dirname, "node_modules/.cache", basename(exe));
        mkdirSync(dirname(copy), { recursive: true });
        copyFileSync(exe, copy);
        const c = spawn(copy, [], { stdio: ["pipe", "pipe", "inherit"] });
        createInterface({ input: c.stdout! }).on("line", (line) => server.ws.send("snapshot:line", line));
        c.on("exit", (code) => {
          server.ws.send("snapshot:exit", `snapshot-server exited (code ${code})`);
          child = undefined;
        });
        return c;
      };
      server.ws.on("snapshot:send", (line: string) => {
        child ??= start();
        child?.stdin?.write(line + "\n");
      });
    },
  };
}

export default defineConfig({
  plugins: [svelte(), snapshotDevBridge()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
});
