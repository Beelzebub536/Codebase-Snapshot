<div align="center">

<img src="docs/media/icon.png" width="96" alt="">

# Codebase Snapshot

**Pack a whole project into one clean file for ChatGPT, Claude, Gemini or any AI chat.**<br>
Pick the files, see the token cost, paste. As a desktop app, a VS Code extension or a terminal command.

[![CI](https://github.com/Beelzebub536/Codebase-Snapshot/actions/workflows/ci.yml/badge.svg)](https://github.com/Beelzebub536/Codebase-Snapshot/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-4C55C9)](LICENSE)
![Windows, macOS, Linux](https://img.shields.io/badge/runs%20on-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-4C55C9)

[Install](#install) · [Terminal](#in-the-terminal) · [Desktop app](#in-the-desktop-app) · [VS Code](#in-vs-code) · [Questions](#questions)

<img src="docs/media/app.gif" width="850" alt="The desktop app: previewing a file, unchecking folders, turning on line numbers and copying the snapshot">

</div>

## Why

Pasting files into an AI chat one by one is slow, and pasting everything wastes tokens on lock files, build output and comments, or leaks your `.env`. Snapshot makes one file that holds only what matters:

- 🧹 **Clean code.** Comments are removed by real parsers for 17 languages, not by regular expressions. A file that can't be parsed is left as it is.
- 🔢 **Token counts.** Per file and in total, with how much of the model's context window you use. Exact for GPT-4o, GPT-4.1 and GPT-4, a marked estimate (`~`) for Claude, Gemini, DeepSeek and Llama.
- 🔒 **Secrets stay out.** `.env` files, private keys and credentials are never included, whatever you click or configure.
- 🙋 **No mystery.** Every file that is left out says why: *ignored by .gitignore (`*.log`)*, *binary*, *too large*.
- 🌿 **Only what changed.** Snapshot just the files git reports as changed, for a quick review.
- ✈️ **Offline and fast.** Nothing leaves your computer. No account, no Node.js, no Python.

<table>
<tr><th>Your file</th><th>In the snapshot</th></tr>
<tr><td valign="top">

```js
// Discount codes and their rates.
const CODES = { WELCOME10: 0.1 };

/**
 * Sum of price * quantity.
 * @param {Item[]} items
 */


export function total(items) {
  // in cents
  return items.reduce(add, 0);
}
```

</td><td valign="top">

```js
const CODES = { WELCOME10: 0.1 };

export function total(items) {
  return items.reduce(add, 0);
}
```

</td></tr>
</table>

## Install

Pick one, or use all three. They share the same engine and the same settings.

| | Windows | macOS | Linux |
|---|---|---|---|
| **Desktop app** | [Installer](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-app-windows-x64-setup.exe) | [Apple Silicon](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-app-macos-arm64.dmg) · [Intel](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-app-macos-x64.dmg) | [.deb](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-app-linux-x64.deb) · [AppImage](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-app-linux-x64.AppImage) |
| **VS Code extension** | [.vsix](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-vscode-windows-x64.vsix) | [Apple Silicon](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-vscode-macos-arm64.vsix) · [Intel](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-vscode-macos-x64.vsix) | [.vsix](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-vscode-linux-x64.vsix) |
| **Terminal** | [.zip](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-cli-windows-x64.zip) | [Apple Silicon](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-cli-macos-arm64.tar.gz) · [Intel](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-cli-macos-x64.tar.gz) | [.tar.gz](https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-cli-linux-x64.tar.gz) |

<details>
<summary><b>Help with installing</b></summary>

**The app is not signed yet**, so your system warns you the first time:
- Windows: click *More info*, then *Run anyway*.
- macOS: open the app once, then go to *System Settings → Privacy & Security* and click *Open Anyway*.

**AppImage:** make it executable first: `chmod +x snapshot-app-linux-x64.AppImage`.

**The .vsix file:** in VS Code open the Extensions view, click `…` at the top, choose *Install from VSIX…* and pick the file.

**Terminal:** unpack the archive and put `snapshot` (`snapshot.exe`) in a folder on your `PATH`. On Linux:

```bash
curl -L https://github.com/Beelzebub536/Codebase-Snapshot/releases/latest/download/snapshot-cli-linux-x64.tar.gz | tar -xz -C ~/.local/bin ./snapshot
```

**With Rust installed**, this works on every platform:

```bash
cargo install --git https://github.com/Beelzebub536/Codebase-Snapshot codebase-snapshot
```

</details>

## In the terminal

<img src="docs/media/cli.gif" width="750" alt="Terminal: snapshot --list shows what is included and why the rest is not; snapshot writes the file and prints the token count">

Go to your project and run:

```bash
snapshot
```

That writes `codebase_snapshot.md`. Paste it or attach it to your chat. More you can do:

```bash
snapshot --list                        # what would be included, and why the rest is not
snapshot --changed                     # only files changed in git
snapshot --include src --model claude  # one folder, counted for Claude
snapshot --stdout | pbcopy             # to the clipboard (Windows: clip, Linux: xclip -sel c)
```

All options: [docs/cli.md](docs/cli.md), or `snapshot --help`.

## In the desktop app

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/app-dark.png">
  <img src="docs/media/app-light.png" width="750" alt="The desktop app: a checkbox tree on the left, the cleaned file on the right, the token gauge at the top">
</picture>

1. **Drop your project folder** on the window.
2. **Uncheck what you don't need.** The gauge at the top shows the tokens; the right side shows each file exactly as the AI will see it.
3. **Click Copy** and paste into your chat. *Generate* saves a file in the project instead.

## In VS Code

<img src="docs/media/vscode.gif" width="750" alt="VS Code: unchecking files in the Snapshot view, then Generate and Copy">

1. **Click the Snapshot icon** in the bar on the left.
2. **Check the files you want.** The status bar shows the token count.
3. **Click the copy button** at the top of the view and paste.

Also in the Command Palette: *Snapshot: Generate Changed Files (git)* and *Snapshot: Generate Open Tabs*.

## Choose what goes in

Snapshot follows your `.gitignore`. For rules that only concern snapshots, add a `.snapshotignore` (same syntax, and it wins):

```gitignore
docs/
*.test.ts
!important.log
```

To share settings with your team, add a `.snapshot.toml`:

```toml
[output]
model = "claude"
line_numbers = true

[filters]
max_size_kb = 100
```

Every setting and named profiles: [docs/config.md](docs/config.md).

## Questions

**Is my code sent anywhere?** No. Everything runs on your computer, including token counting.

**Can removing comments break my code?** Your files are never changed, only the snapshot. Each cleaned file is parsed again, and if it no longer parses the original text is used. We compared more than 16,000 real Python, JavaScript, TypeScript, C and Ruby files before and after with those languages' own parsers: no differences.

**I want the comments.** Use `--keep-comments`, or the *Keep comments* option.

**How is it different from Repomix?** [Repomix](https://github.com/yamadashy/repomix) is a great tool and does things Snapshot doesn't, such as remote repositories and code compression. Choose Snapshot if you want to pick files in a window, see why each file is in or out, and run a single program without Node.js.

**Which languages get their comments removed?** Python, JavaScript, TypeScript, TSX, C, C++, Go, Rust, Java, C#, CSS, HTML, Bash, Ruby, PHP, Kotlin and Swift. Other text files are included as they are.

## Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/Beelzebub536/Codebase-Snapshot/issues). To build it yourself you need [Rust](https://rustup.rs) and, for the app and the extension, [Node.js](https://nodejs.org):

```bash
cargo test --workspace
```

- `crates/`: the engine (`snapshot-core`), the terminal command and the server the two others talk to ([protocol](docs/protocol.md))
- [`apps/desktop`](apps/desktop/README.md): the desktop app (Tauri and Svelte)
- [`extensions/vscode`](extensions/vscode/README.md): the VS Code extension

If Snapshot saves you some copy-pasting, a ⭐ helps others find it.

## License

[MIT](LICENSE)
