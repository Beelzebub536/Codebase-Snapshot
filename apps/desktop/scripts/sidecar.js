// Builds snapshot-server (release) and copies it where Tauri expects a sidecar: binaries/<name>-<target-triple>[.exe].
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repo = resolve(app, "../..");
const triple = /host: (\S+)/.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))[1];
const exe = process.platform === "win32" ? ".exe" : "";
execFileSync("cargo", ["build", "--release", "-p", "snapshot-server"], { cwd: repo, stdio: "inherit" });
mkdirSync(join(app, "src-tauri", "binaries"), { recursive: true });
copyFileSync(join(repo, "target", "release", `snapshot-server${exe}`), join(app, "src-tauri", "binaries", `snapshot-server-${triple}${exe}`));
