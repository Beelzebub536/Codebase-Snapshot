# snapshot — working rules

Rust rewrite (v4) of the C++/ImGui "codebase snapshot" tool. Spec: `docs/spec.md`. Decisions that override it: `docs/decisions.md`. Current phase: `plan.md`.

## Coding guidelines (always)

Follow the ponytail guidelines on every change:
- Smallest complete change: solve the whole task with the least new code. No speculative options, wrappers, abstractions or "for later" code.
- Reuse before writing: this codebase, then std, then an existing dependency. Never add a dependency for a few lines.
- Keep the structure: core logic in `snapshot-core`, front ends (CLI, server, extension) only translate and print.
- One responsibility per file; small, focused modules.
- Non-trivial logic ships with a test. Run `cargo test --workspace` and `cargo clippy --workspace -- -D warnings` before calling anything done.
- Known limits get a comment: `// shortcut: <the limit>, <when to upgrade>`.
- Never cut: input validation, error handling that prevents data loss, security (argument arrays, never shell strings), determinism of output.

## Repo facts
- Line endings are LF (`.gitattributes`); golden-file tests depend on it.
- Windows toolchain is MSVC (`stable-x86_64-pc-windows-msvc`), not MSYS2.
