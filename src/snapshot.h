#pragma once

#include "file_tree.h"

#include <filesystem>
#include <functional>
#include <string>
#include <vector>

namespace fs = std::filesystem;

// ── SnapshotOptions ───────────────────────────────────────────────────────────

enum class BlankLineMode {
    Keep,        // preserve all blank lines as-is
    Collapse,    // collapse consecutive blank lines into one (auto_v2 default)
    RemoveAll,   // remove every blank line entirely
};

struct SnapshotOptions {
    bool          strip_comments  = true;
    bool          add_line_nums   = false;
    BlankLineMode blank_lines     = BlankLineMode::Collapse;
    bool          strip_trailing  = true;  // strip trailing whitespace from each line
    std::string   output_path     = "codebase_snapshot.txt";
};

// ── Result ────────────────────────────────────────────────────────────────────

struct SnapshotResult {
    int  total_files = 0;
    int  total_lines = 0;
    bool success     = false;
    std::string error_msg;
};

// ── Public API ────────────────────────────────────────────────────────────────

// Create a TXT snapshot from the selected files.
// `root`      – scanned FileNode tree (only checked leaves are processed)
// `base_path` – the root directory path (for computing relative paths)
// `opts`      – processing options
// `log_cb`    – optional callback called with each log line (thread-safe via caller)
SnapshotResult create_snapshot(
    const FileNode&           root,
    const fs::path&           base_path,
    const SnapshotOptions&    opts,
    std::function<void(std::string)> log_cb = nullptr);
