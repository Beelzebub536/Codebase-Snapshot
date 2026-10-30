# snapshot

Packs a codebase into one clean text file for pasting into an AI assistant: strips comments and junk files, keeps structure and code, and reports the token cost.

Status: early development (v4 rewrite of the C++/ImGui v3.2 tool). Not usable yet.

## Build

```
cargo build
cargo test
cargo run -p snapshot-cli
```

See [docs/plan.md](docs/plan.md) for the full plan and [docs/decisions.md](docs/decisions.md) for decisions made so far.
