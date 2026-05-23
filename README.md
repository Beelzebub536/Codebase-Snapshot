# Codebase Snapshot

A desktop tool that packs an entire codebase into a single clean text file — ready to paste into any AI assistant (Claude, ChatGPT, Gemini, etc.). It strips comments, collapses blank lines, and lets you hand-pick exactly which files go in, all through a minimal GUI.

> **Why this exists:** AI context windows are limited and expensive. Feeding a raw codebase wastes most of that budget on comments, blank lines, and files the AI doesn't need. This tool trims the fat so you can fit more actual code.

---

## Features

- **AST-accurate comment removal** via [tree-sitter](https://tree-sitter.github.io/tree-sitter/) — not regex. Handles docstrings, block comments, inline comments correctly across 15 languages.
- **Interactive file tree** — check/uncheck individual files and folders. Folder checkboxes show a mixed state when partially selected.
- **Blank line control** — keep, collapse (consecutive → one), or remove all blank lines.
- **Trailing whitespace stripping** — removes invisible characters that waste tokens.
- **Directory tree header** — the output starts with a full `├──`-style project tree so the AI understands your structure at a glance.
- **Background processing** — the GUI stays responsive while the snapshot is being generated.
- **Zero runtime dependencies** — everything (GLFW, ImGui, tree-sitter, all grammars) is fetched and compiled automatically by CMake.

---

## Screenshot / Layout

```
┌─────────────────────────────────────────────────────────────────────┐
│  Codebase Snapshot   [C:/Users/me/projects/myapp       ]  [ Load ]  │
├────────────────────────────┬────────────────────────────────────────┤
│ ▼ 📂 myapp                 │ Options                                │
│   [☑] Select all [☐] None  │   [☑] Strip comments (tree-sitter)    │
│                            │   [☐] Add line numbers                 │
│   ▼ 📁 src/                │   [☐] Exclude config files             │
│     [☑] 📄 main.cpp        │   [☑] Strip trailing whitespace        │
│     [☑] 📄 app.cpp         │                                        │
│     [☐] 📄 test.cpp        │   Blank lines                          │
│   ▶ 📁 include/  [—]       │   ( ) Keep  (●) Collapse  ( ) Remove   │
│     [☑] 📄 config.h        │                                        │
│   ▶ 📁 third_party/  [☐]   │   Output file                         │
│                            │   [ codebase_snapshot.txt            ] │
│                            │                                        │
│                            │   [        Generate Snapshot         ] │
│                            │                                        │
│                            │   Log ──────────────────────────────── │
│                            │     processed: src/main.cpp (84 lines) │
│                            │     processed: src/app.cpp (201 lines) │
│                            │   ✅ Snapshot saved → snapshot.txt     │
├────────────────────────────┴────────────────────────────────────────┤
│  ✅ Done — 18 files, 2 341 lines                                    │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Supported Languages

| File extension(s)       | Parser                  | What gets removed              |
|-------------------------|-------------------------|--------------------------------|
| `.py`                   | tree-sitter-python      | `#` comments and docstrings    |
| `.js` `.jsx`            | tree-sitter-javascript  | `//` and `/* */`               |
| `.ts` `.tsx`            | tree-sitter-typescript  | `//` and `/* */`               |
| `.c` `.h`               | tree-sitter-c           | `//` and `/* */`               |
| `.cpp` `.hpp` `.cc`     | tree-sitter-cpp         | `//` and `/* */`               |
| `.go`                   | tree-sitter-go          | `//` and `/* */`               |
| `.rs`                   | tree-sitter-rust        | `//` `/* */` `//!` `/*!`       |
| `.java` `.kt`           | tree-sitter-java        | `//` and `/* */`               |
| `.cs`                   | tree-sitter-c-sharp     | `//` and `/* */`               |
| `.css` `.scss`          | tree-sitter-css         | `/* */`                        |
| `.html` `.htm`          | tree-sitter-html        | `<!-- -->`                     |
| `.sh` `.bash`           | tree-sitter-bash        | `#`                            |
| `.rb`                   | tree-sitter-ruby        | `#`                            |
| `.php`                  | tree-sitter-php         | `//` `#` and `/* */`           |

---

## Output Format

```
CODEBASE STRUCTURE
================================================================================
myapp
├── src
│   ├── main.cpp
│   └── app.cpp
└── include
    └── config.h


FILE: src/main.cpp
int main() {
    return 0;
}

FILE: include/config.h
#pragma once
static const int MAX = 100;
```

---

## Requirements

| Requirement    | Minimum version / notes                          |
|----------------|--------------------------------------------------|
| CMake          | 3.20                                             |
| C++ compiler   | C++20 — GCC 11+, Clang 13+, or MSVC 2022        |
| OpenGL         | 3.3 core profile                                 |
| Git            | Required by CMake FetchContent to clone deps     |

All other dependencies — GLFW, Dear ImGui, tree-sitter core, and all 14 language grammars — are downloaded and compiled automatically. You do not need to install them.

---

## Build Instructions

### Windows — MSYS2 (UCRT64) · Recommended for GCC on Windows

Open the **UCRT64** shell from your Start menu (not the default MSYS2 shell).

```bash
# 1. Install build tools (skip any you already have)
pacman -S mingw-w64-ucrt-x86_64-gcc \
          mingw-w64-ucrt-x86_64-cmake \
          mingw-w64-ucrt-x86_64-ninja \
          git

# 2. Clone and enter the project
git clone https://github.com/your-username/codebase-snapshot.git
cd codebase-snapshot

# 3. Configure
cmake -B build -G "MinGW Makefiles" -DCMAKE_BUILD_TYPE=Release

# 4. Build  (use -j with your CPU core count)
cmake --build build -j8

# 5. Run — the binary is copied to the project root
./snapshot.exe
```

> **VS Code users:** Set `"cmake.generator": "MinGW Makefiles"` in your workspace settings and point `cmake.cmakePath` to `C:/msys64/ucrt64/bin/cmake.exe`. The CMake Tools extension will handle the rest.

---

### Windows — MSVC (Visual Studio 2022)

Open a **Developer Command Prompt for VS 2022** or use the Visual Studio CMake integration directly.

```bat
git clone https://github.com/your-username/codebase-snapshot.git
cd codebase-snapshot

cmake -B build -G "Visual Studio 17 2022" -A x64
cmake --build build --config Release

build\Release\snapshot.exe
```

To open in the IDE: **File → Open → CMake...** and select `CMakeLists.txt`. Visual Studio will configure automatically.

---

### Windows — MinGW-w64 (standalone, without MSYS2)

If you have a standalone MinGW-w64 installation (e.g. from winlibs.com):

```bat
cmake -B build -G "MinGW Makefiles" -DCMAKE_BUILD_TYPE=Release ^
      -DCMAKE_C_COMPILER=gcc -DCMAKE_CXX_COMPILER=g++
cmake --build build -j8
```

---

### Linux (Ubuntu / Debian)

```bash
# Install system dependencies
sudo apt update
sudo apt install build-essential cmake git \
     libgl1-mesa-dev libxrandr-dev libxinerama-dev \
     libxcursor-dev libxi-dev libwayland-dev libxkbcommon-dev

git clone https://github.com/your-username/codebase-snapshot.git
cd codebase-snapshot

cmake -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j$(nproc)
./snapshot
```

For other distros replace the `apt` packages with the equivalent for `dnf` (Fedora), `pacman` (Arch), etc. You need: `mesa-libGL-devel`, `libXrandr-devel`, `libXinerama-devel`, `libXcursor-devel`, `libXi-devel`.

---

### macOS

```bash
# Install Xcode command line tools if you haven't
xcode-select --install

# Install CMake (via Homebrew or the official .dmg)
brew install cmake

git clone https://github.com/your-username/codebase-snapshot.git
cd codebase-snapshot

cmake -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j$(sysctl -n hw.logicalcpu)
./snapshot
```

---

### Clang (any platform)

```bash
cmake -B build \
      -DCMAKE_C_COMPILER=clang \
      -DCMAKE_CXX_COMPILER=clang++ \
      -DCMAKE_BUILD_TYPE=Release
cmake --build build -j$(nproc)
```

---

## First Build Note

The first `cmake` configure step clones ~15 Git repositories (GLFW, ImGui, tree-sitter, and one grammar per language). This takes a few minutes depending on your internet connection. Subsequent builds are fast — the sources are cached in `build/_deps/` and are not re-downloaded.

---

## Project Structure

```
codebase-snapshot/
├── CMakeLists.txt            # Build system — fetches all deps via FetchContent
├── main.cpp                  # Entry point: GLFW + OpenGL3 + ImGui init & loop
├── src/
│   ├── app.h / app.cpp       # GUI layout, theme, user actions
│   ├── file_tree.h / .cpp    # Directory scanner and tri-state checkbox tree
│   ├── comment_remover.h / .cpp  # tree-sitter query dispatcher
│   └── snapshot.h / .cpp     # Output generator (runs on a background thread)
└── README.md
```

---

## Acknowledgements

This project is built on the shoulders of three excellent open-source libraries. Their licenses must be respected when distributing.

### [tree-sitter](https://github.com/tree-sitter/tree-sitter)
© 2018 Max Brunsfeld — [MIT License](https://github.com/tree-sitter/tree-sitter/blob/master/LICENSE)

The core parsing engine used for all comment detection. tree-sitter builds a concrete syntax tree for source code, which is how this tool can remove comments accurately without misidentifying comment-like characters inside strings.

The following tree-sitter language grammars are used, all under the MIT License:

| Grammar | Repository | Authors |
|---------|-----------|---------|
| tree-sitter-python | [link](https://github.com/tree-sitter/tree-sitter-python) | tree-sitter contributors |
| tree-sitter-javascript | [link](https://github.com/tree-sitter/tree-sitter-javascript) | tree-sitter contributors |
| tree-sitter-typescript | [link](https://github.com/tree-sitter/tree-sitter-typescript) | tree-sitter contributors |
| tree-sitter-c | [link](https://github.com/tree-sitter/tree-sitter-c) | tree-sitter contributors |
| tree-sitter-cpp | [link](https://github.com/tree-sitter/tree-sitter-cpp) | tree-sitter contributors |
| tree-sitter-go | [link](https://github.com/tree-sitter/tree-sitter-go) | tree-sitter contributors |
| tree-sitter-rust | [link](https://github.com/tree-sitter/tree-sitter-rust) | tree-sitter contributors |
| tree-sitter-java | [link](https://github.com/tree-sitter/tree-sitter-java) | tree-sitter contributors |
| tree-sitter-c-sharp | [link](https://github.com/tree-sitter/tree-sitter-c-sharp) | tree-sitter contributors |
| tree-sitter-css | [link](https://github.com/tree-sitter/tree-sitter-css) | tree-sitter contributors |
| tree-sitter-html | [link](https://github.com/tree-sitter/tree-sitter-html) | tree-sitter contributors |
| tree-sitter-bash | [link](https://github.com/tree-sitter/tree-sitter-bash) | tree-sitter contributors |
| tree-sitter-ruby | [link](https://github.com/tree-sitter/tree-sitter-ruby) | tree-sitter contributors |
| tree-sitter-php | [link](https://github.com/tree-sitter/tree-sitter-php) | tree-sitter contributors |

### [Dear ImGui](https://github.com/ocornut/imgui)
© 2014–2024 Omar Cornut — [MIT License](https://github.com/ocornut/imgui/blob/master/LICENSE.txt)

The immediate-mode GUI library powering the entire interface.

### [GLFW](https://github.com/glfw/glfw)
© 2002–2006 Marcus Geelnard, © 2006–2019 Camilla Löwy — [zlib License](https://github.com/glfw/glfw/blob/master/LICENSE.md)

Window creation and OpenGL context management.

---

## License

MIT — see [LICENSE](LICENSE).