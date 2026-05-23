#pragma once

#include <filesystem>
#include <string>
#include <vector>

namespace fs = std::filesystem;

// ── Default filters (mirror auto_v2.py) ──────────────────────────────────────

inline const std::vector<std::string> DEFAULT_IGNORE_DIRS = {
    ".next", "node_modules", ".git", "public", "dist", "migrations",
    ".vercel", "__pycache__", ".venv", "venv", ".env", "data",
    "generated", "components", "build", ".cache", "coverage"
};

inline const std::vector<std::string> DEFAULT_IGNORE_FILES = {
    "package-lock.json", "README.md", "next-env.d.ts", ".gitignore",
    ".DS_Store", ".env", "favicon.ico", "yarn.lock", "pnpm-lock.yaml",
    "codebase_snapshot.txt", "auto.py", "auto_v2.py", "snapshot"
};

inline const std::vector<std::string> BINARY_EXTENSIONS = {
    ".png",".jpg",".jpeg",".gif",".svg",".ico",".exe",".bin",".pdf",
    ".zip",".tar",".gz",".woff",".woff2",".ttf",".eot",".mp4",".mp3",
    ".webp",".lock",".o",".a",".so",".dylib",".dll"
};

inline const std::vector<std::string> CONFIG_EXTENSIONS = {
    ".json",".yaml",".yml",".toml",".ini",".cfg",".conf",
    ".env",".env.example"
};

inline constexpr std::uintmax_t MAX_FILE_BYTES = 200 * 1024; // 200 KB

// ── CheckState ───────────────────────────────────────────────────────────────

enum class CheckState { Unchecked = 0, Mixed = 1, Checked = 2 };

// ── FileNode ──────────────────────────────────────────────────────────────────

struct FileNode {
    std::string   name;          // display name (filename / dirname)
    fs::path      path;          // absolute path
    bool          is_dir  = false;
    bool          checked = true; // leaf selection

    std::vector<FileNode> children; // non-empty only for dirs

    // ── Tristate for directories ──────────────────────────────────────────────
    // Returns the effective selection state of this node.
    CheckState check_state() const;

    // Recursively set all leaves under this node to `val`.
    void set_all(bool val);

    // Collect all selected (leaf) file paths into `out`.
    void collect_selected(std::vector<fs::path>& out) const;
};

// ── Directory scanner ─────────────────────────────────────────────────────────

struct ScanOptions {
    std::vector<std::string> ignore_dirs  = DEFAULT_IGNORE_DIRS;
    std::vector<std::string> ignore_files = DEFAULT_IGNORE_FILES;
    bool exclude_config = false;
};

// Build a FileNode tree rooted at `root_path`.
// Returns false if `root_path` is not a directory.
bool scan_directory(const fs::path& root_path,
                    FileNode&       out,
                    const ScanOptions& opts = {});

// ── Helpers ───────────────────────────────────────────────────────────────────

bool is_binary_extension(const std::string& ext);
bool is_config_extension(const std::string& ext);
bool is_text_file(const fs::path& p, bool exclude_config);
