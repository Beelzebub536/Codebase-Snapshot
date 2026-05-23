#pragma once

#include "file_tree.h"
#include "snapshot.h"

#include <atomic>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

// ── AppState ──────────────────────────────────────────────────────────────────

struct AppState {
    // ── Directory ─────────────────────────────────────────────────────────────
    char    path_buf[1024] = ".";
    bool    tree_loaded    = false;
    FileNode root_node;

    // ── Snapshot options ──────────────────────────────────────────────────────
    bool strip_comments  = true;
    bool add_line_nums   = false;
    bool exclude_config  = false;
    bool strip_trailing  = true;

    // blank_lines: 0=Keep, 1=Collapse, 2=RemoveAll
    int  blank_line_mode = 1;

    char out_path[512]   = "codebase_snapshot.txt";

    // ── Filter overrides ──────────────────────────────────────────────────────
    // (shown in an "Advanced" collapsible panel)
    char extra_ignore_dirs[512]  = "";   // comma-separated user additions
    char extra_ignore_files[512] = "";   // comma-separated user additions

    // ── Run state ─────────────────────────────────────────────────────────────
    std::atomic<bool>  running{false};
    std::thread        worker;

    // Log lines (written by worker, read by GUI)
    std::mutex              log_mutex;
    std::vector<std::string> log_lines;
    bool                    scroll_log = false;

    // Last result
    SnapshotResult last_result;
};

// ── GUI entry points ──────────────────────────────────────────────────────────

// Apply the minimalist dark theme to the current ImGui context.
void apply_theme();

// Render the entire UI for one frame.
void render_app(AppState& state);

// ── Actions (called from GUI) ─────────────────────────────────────────────────

// (Re)scan the directory in `state.path_buf` and populate `state.root_node`.
void action_load_tree(AppState& state);

// Start a background worker that runs create_snapshot().
void action_run_snapshot(AppState& state);
