// Builds snapshot-server in release mode, bundles it into bin/, and packages a platform VSIX.
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const ext = path.resolve(__dirname, "..");
const repo = path.resolve(ext, "../..");
const exe = process.platform === "win32" ? "snapshot-server.exe" : "snapshot-server";
const target = `${process.platform}-${process.arch}`; // vsce names: win32-x64, linux-x64, darwin-arm64, ...

const run = (cmd, args, cwd) => execFileSync(cmd, args, { cwd, stdio: "inherit" });
run("cargo", ["build", "--release", "-p", "snapshot-server"], repo);
fs.mkdirSync(path.join(ext, "bin"), { recursive: true });
fs.copyFileSync(path.join(repo, "target", "release", exe), path.join(ext, "bin", exe));
fs.copyFileSync(path.join(repo, "LICENSE"), path.join(ext, "LICENSE"));
run(process.execPath, [require.resolve("@vscode/vsce/vsce"), "package", "--target", target, "--allow-missing-repository"], ext);
