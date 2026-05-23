#include "app.h"

#include "imgui.h"
#include "imgui_internal.h"   // ImGuiItemFlags_MixedValue (tri-state checkbox)

#include <algorithm>
#include <filesystem>
#include <sstream>
#include <string>

namespace fs = std::filesystem;

// ── Theme ─────────────────────────────────────────────────────────────────────

void apply_theme() {
    ImGuiStyle& s = ImGui::GetStyle();
    s.WindowRounding    = 4.f;
    s.ChildRounding     = 4.f;
    s.FrameRounding     = 3.f;
    s.PopupRounding     = 3.f;
    s.ScrollbarRounding = 3.f;
    s.GrabRounding      = 3.f;
    s.TabRounding       = 3.f;
    s.WindowBorderSize  = 1.f;
    s.FrameBorderSize   = 0.f;
    s.ItemSpacing       = ImVec2(8.f, 6.f);
    s.FramePadding      = ImVec2(6.f, 4.f);
    s.IndentSpacing     = 16.f;
    s.ScrollbarSize     = 10.f;

    ImVec4* c = s.Colors;
    // Base
    c[ImGuiCol_WindowBg]         = ImVec4(0.09f, 0.09f, 0.10f, 1.f);
    c[ImGuiCol_ChildBg]          = ImVec4(0.07f, 0.07f, 0.08f, 1.f);
    c[ImGuiCol_PopupBg]          = ImVec4(0.10f, 0.10f, 0.11f, 1.f);
    c[ImGuiCol_Border]           = ImVec4(0.22f, 0.22f, 0.25f, 1.f);
    // Text
    c[ImGuiCol_Text]             = ImVec4(0.92f, 0.92f, 0.94f, 1.f);
    c[ImGuiCol_TextDisabled]     = ImVec4(0.44f, 0.44f, 0.50f, 1.f);
    // Frames
    c[ImGuiCol_FrameBg]          = ImVec4(0.14f, 0.14f, 0.16f, 1.f);
    c[ImGuiCol_FrameBgHovered]   = ImVec4(0.18f, 0.18f, 0.22f, 1.f);
    c[ImGuiCol_FrameBgActive]    = ImVec4(0.20f, 0.20f, 0.26f, 1.f);
    // Title
    c[ImGuiCol_TitleBg]          = ImVec4(0.07f, 0.07f, 0.08f, 1.f);
    c[ImGuiCol_TitleBgActive]    = ImVec4(0.09f, 0.09f, 0.10f, 1.f);
    // Scrollbar
    c[ImGuiCol_ScrollbarBg]      = ImVec4(0.07f, 0.07f, 0.08f, 1.f);
    c[ImGuiCol_ScrollbarGrab]    = ImVec4(0.25f, 0.25f, 0.30f, 1.f);
    c[ImGuiCol_ScrollbarGrabHovered] = ImVec4(0.32f, 0.32f, 0.40f, 1.f);
    // Accent — cool blue
    const ImVec4 accent     = ImVec4(0.24f, 0.52f, 0.88f, 1.f);
    const ImVec4 accentHov  = ImVec4(0.30f, 0.60f, 0.95f, 1.f);
    const ImVec4 accentAct  = ImVec4(0.20f, 0.45f, 0.80f, 1.f);
    c[ImGuiCol_Header]           = ImVec4(0.24f, 0.52f, 0.88f, 0.30f);
    c[ImGuiCol_HeaderHovered]    = ImVec4(0.24f, 0.52f, 0.88f, 0.50f);
    c[ImGuiCol_HeaderActive]     = ImVec4(0.24f, 0.52f, 0.88f, 0.70f);
    c[ImGuiCol_Button]           = accentAct;
    c[ImGuiCol_ButtonHovered]    = accentHov;
    c[ImGuiCol_ButtonActive]     = accentAct;
    c[ImGuiCol_CheckMark]        = accent;
    c[ImGuiCol_SliderGrab]       = accent;
    c[ImGuiCol_SliderGrabActive] = accentHov;
    c[ImGuiCol_SeparatorHovered] = accent;
    c[ImGuiCol_SeparatorActive]  = accentHov;
    c[ImGuiCol_Tab]              = ImVec4(0.12f, 0.12f, 0.14f, 1.f);
    c[ImGuiCol_TabHovered]       = accentHov;
    c[ImGuiCol_TabActive]        = accent;
    c[ImGuiCol_TableHeaderBg]    = ImVec4(0.12f, 0.12f, 0.14f, 1.f);
    c[ImGuiCol_TableBorderLight] = ImVec4(0.20f, 0.20f, 0.24f, 1.f);
}

// ── File tree renderer ────────────────────────────────────────────────────────

// Render a single FileNode row (checkbox + label).
// Returns true if the tree was modified (any checkbox changed).
static bool render_file_node(FileNode& node, bool is_root = false) {
    bool changed = false;

    if (node.is_dir) {
        // ── Tristate checkbox ──────────────────────────────────────────────────
        CheckState cs  = node.check_state();
        bool       chk = (cs == CheckState::Checked);
        bool       mix = (cs == CheckState::Mixed);

        ImGui::PushID(node.path.c_str());
        ImGui::PushItemFlag(ImGuiItemFlags_MixedValue, mix);
        if (ImGui::Checkbox("##cb", &chk)) {
            node.set_all(chk);
            changed = true;
        }
        ImGui::PopItemFlag();
        ImGui::PopID();

        ImGui::SameLine(0, 4);

        // ── TreeNode ────────────────────────────────────────────────────────────
        ImGuiTreeNodeFlags flags =
            ImGuiTreeNodeFlags_SpanAvailWidth |
            ImGuiTreeNodeFlags_OpenOnArrow    |
            ImGuiTreeNodeFlags_OpenOnDoubleClick;
        if (is_root) flags |= ImGuiTreeNodeFlags_DefaultOpen;

        std::string label = (is_root ? "\xF0\x9F\x97\x82  " : "\xF0\x9F\x93\x81  ") + node.name;

        bool open = ImGui::TreeNodeEx(node.path.c_str(), flags, "%s", label.c_str());
        if (open) {
            for (auto& child : node.children) {
                if (render_file_node(child)) changed = true;
            }
            ImGui::TreePop();
        }
    } else {
        // ── Leaf file ──────────────────────────────────────────────────────────
        ImGui::PushID(node.path.c_str());
        if (ImGui::Checkbox("##cb", &node.checked)) changed = true;
        ImGui::PopID();

        ImGui::SameLine(0, 4);

        // Dim unchecked files slightly
        if (!node.checked) ImGui::PushStyleColor(ImGuiCol_Text,
            ImGui::GetStyleColorVec4(ImGuiCol_TextDisabled));

        ImGui::TextUnformatted(("\xF0\x9F\x93\x84  " + node.name).c_str());

        if (!node.checked) ImGui::PopStyleColor();
    }

    return changed;
}

// ── Status bar colour ─────────────────────────────────────────────────────────

static void status_bar(AppState& state) {
    // Count selected files
    std::vector<fs::path> sel;
    if (state.tree_loaded) state.root_node.collect_selected(sel);

    ImGui::PushStyleColor(ImGuiCol_ChildBg, ImVec4(0.06f, 0.06f, 0.07f, 1.f));
    ImGui::BeginChild("##status", {0.f, 22.f}, false,
        ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoScrollWithMouse);
    ImGui::SetCursorPosY(ImGui::GetCursorPosY() + 3.f);
    if (state.running) {
        ImGui::TextColored({0.9f, 0.7f, 0.2f, 1.f}, "  ⏳ Generating snapshot…");
    } else if (state.last_result.success) {
        ImGui::TextColored({0.3f, 0.9f, 0.4f, 1.f},
            "  ✅ Done — %d files, %d lines",
            state.last_result.total_files,
            state.last_result.total_lines);
    } else if (!state.last_result.error_msg.empty()) {
        ImGui::TextColored({0.9f, 0.3f, 0.3f, 1.f},
            "  ❌ %s", state.last_result.error_msg.c_str());
    } else {
        ImGui::TextDisabled("  %zu file(s) selected",
            state.tree_loaded ? sel.size() : 0u);
    }
    ImGui::EndChild();
    ImGui::PopStyleColor();
}

// ── Main render ───────────────────────────────────────────────────────────────

void render_app(AppState& state) {
    // Full-window docking surface
    ImGuiIO& io = ImGui::GetIO();
    ImGui::SetNextWindowPos({0, 0});
    ImGui::SetNextWindowSize(io.DisplaySize);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, {0.f, 0.f});
    ImGui::Begin("##root", nullptr,
        ImGuiWindowFlags_NoDecoration |
        ImGuiWindowFlags_NoMove       |
        ImGuiWindowFlags_NoSavedSettings |
        ImGuiWindowFlags_NoBringToFrontOnFocus);
    ImGui::PopStyleVar();

    // ── Top toolbar ─────────────────────────────────────────────────────────
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, {8.f, 8.f});
    ImGui::BeginChild("##toolbar", {0.f, 40.f}, false,
        ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoScrollWithMouse);

    ImGui::SetCursorPosY(ImGui::GetCursorPosY() + 4.f);
    ImGui::TextColored({0.24f, 0.52f, 0.88f, 1.f}, "Codebase Snapshot");
    ImGui::SameLine(0, 16);

    // Path input + Load
    float avail = ImGui::GetContentRegionAvail().x;
    ImGui::SetNextItemWidth(avail - 72.f);
    bool enter = ImGui::InputText("##path", state.path_buf, sizeof(state.path_buf),
        ImGuiInputTextFlags_EnterReturnsTrue);
    ImGui::SameLine(0, 6);
    if ((ImGui::Button("Load", {64.f, 0.f}) || enter) && !state.running) {
        action_load_tree(state);
    }

    ImGui::EndChild();
    ImGui::PopStyleVar();

    ImGui::Separator();

    // ── Body (left tree | right options+log) ─────────────────────────────────
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, {8.f, 8.f});

    float body_h  = io.DisplaySize.y - 40.f - 22.f - 2.f; // toolbar + statusbar + sep
    float tree_w  = io.DisplaySize.x * 0.40f;

    // ── Left: file tree ─────────────────────────────────────────────────────
    ImGui::BeginChild("##left", {tree_w, body_h}, false);

    if (!state.tree_loaded) {
        ImGui::Spacing();
        ImGui::TextDisabled("  Enter a directory path above and click Load.");
    } else {
        // Select-all / deselect-all buttons
        if (ImGui::SmallButton("Select all"))   state.root_node.set_all(true);
        ImGui::SameLine(0, 8);
        if (ImGui::SmallButton("Deselect all")) state.root_node.set_all(false);
        ImGui::Spacing();

        ImGui::BeginChild("##tree_scroll", {0.f, 0.f}, false,
            ImGuiWindowFlags_HorizontalScrollbar);
        render_file_node(state.root_node, /*is_root=*/true);
        ImGui::EndChild();
    }

    ImGui::EndChild();

    ImGui::SameLine(0, 0);

    // Vertical separator — drawn manually; SeparatorEx is an internal ImGui API.
    {
        ImVec2 p   = ImGui::GetCursorScreenPos();
        ImU32  col = ImGui::ColorConvertFloat4ToU32(
                         ImGui::GetStyleColorVec4(ImGuiCol_Border));
        ImGui::GetWindowDrawList()->AddLine(
            ImVec2(p.x, p.y),
            ImVec2(p.x, p.y + body_h),
            col, 1.f);
        // Advance cursor by 1 px so the right panel starts correctly
        ImGui::SetCursorScreenPos(ImVec2(p.x + 1.f, p.y));
        ImGui::Dummy(ImVec2(1.f, body_h));
    }
    ImGui::SameLine(0, 0);

    // ── Right: options + run + log ───────────────────────────────────────────
    ImGui::BeginChild("##right", {0.f, body_h}, false);

    // ── Options ───────────────────────────────────────────────────────────────
    ImGui::SeparatorText("Options");
    ImGui::Checkbox("Strip comments (tree-sitter)", &state.strip_comments);
    ImGui::Checkbox("Add line numbers",              &state.add_line_nums);
    ImGui::Checkbox("Exclude config files",          &state.exclude_config);
    ImGui::Checkbox("Strip trailing whitespace",     &state.strip_trailing);

    ImGui::Spacing();
    ImGui::TextDisabled("Blank lines");
    ImGui::RadioButton("Keep",        &state.blank_line_mode, 0); ImGui::SameLine();
    ImGui::RadioButton("Collapse",    &state.blank_line_mode, 1); ImGui::SameLine();
    ImGui::RadioButton("Remove all",  &state.blank_line_mode, 2);

    // ── Output ────────────────────────────────────────────────────────────────
    ImGui::Spacing();
    ImGui::SeparatorText("Output file");
    ImGui::SetNextItemWidth(-1.f);
    ImGui::InputText("##out", state.out_path, sizeof(state.out_path));

    // ── Advanced (collapsible) ────────────────────────────────────────────────
    ImGui::Spacing();
    if (ImGui::CollapsingHeader("Advanced filters")) {
        ImGui::TextDisabled("Extra ignore dirs (comma-separated):");
        ImGui::SetNextItemWidth(-1.f);
        ImGui::InputText("##xdirs", state.extra_ignore_dirs,
                          sizeof(state.extra_ignore_dirs));
        ImGui::TextDisabled("Extra ignore files (comma-separated):");
        ImGui::SetNextItemWidth(-1.f);
        ImGui::InputText("##xfiles", state.extra_ignore_files,
                          sizeof(state.extra_ignore_files));
    }

    // ── Run button ────────────────────────────────────────────────────────────
    ImGui::Spacing();
    {
        bool disabled = state.running.load() || !state.tree_loaded;
        if (disabled) ImGui::BeginDisabled();

        ImGui::PushStyleColor(ImGuiCol_Button,
            ImVec4(0.15f, 0.48f, 0.22f, 1.f));
        ImGui::PushStyleColor(ImGuiCol_ButtonHovered,
            ImVec4(0.20f, 0.60f, 0.28f, 1.f));
        ImGui::PushStyleColor(ImGuiCol_ButtonActive,
            ImVec4(0.12f, 0.38f, 0.18f, 1.f));

        const char* btn_label = state.running ? "  Generating…  " : "  Generate Snapshot  ";
        if (ImGui::Button(btn_label, {-1.f, 38.f})) {
            action_run_snapshot(state);
        }
        ImGui::PopStyleColor(3);

        if (disabled) ImGui::EndDisabled();
    }

    // ── Log ────────────────────────────────────────────────────────────────────
    ImGui::Spacing();
    ImGui::SeparatorText("Log");

    ImGui::BeginChild("##log", {0.f, 0.f}, false,
        ImGuiWindowFlags_HorizontalScrollbar);
    {
        std::lock_guard<std::mutex> lk(state.log_mutex);
        for (const auto& line : state.log_lines) {
            if (line.rfind("✅", 0) == 0 || line.rfind("  processed:", 0) == 0) {
                ImGui::TextColored({0.4f, 0.9f, 0.5f, 1.f}, "%s", line.c_str());
            } else if (line.rfind("❌", 0) == 0 || line.rfind("  skip", 0) == 0) {
                ImGui::TextColored({0.9f, 0.5f, 0.3f, 1.f}, "%s", line.c_str());
            } else {
                ImGui::TextUnformatted(line.c_str());
            }
        }
        if (state.scroll_log) {
            ImGui::SetScrollHereY(1.0f);
            state.scroll_log = false;
        }
    }
    ImGui::EndChild();

    ImGui::EndChild(); // ##right
    ImGui::PopStyleVar();

    // ── Status bar ───────────────────────────────────────────────────────────
    ImGui::SetCursorPosY(io.DisplaySize.y - 22.f);
    status_bar(state);

    ImGui::End();
}

// ── Action: load tree ─────────────────────────────────────────────────────────

void action_load_tree(AppState& state) {
    fs::path p = fs::path(state.path_buf);
    std::error_code ec;
    p = fs::absolute(p, ec);

    ScanOptions opts;
    opts.exclude_config = state.exclude_config;

    // Apply user-supplied extra ignore dirs
    {
        std::istringstream ss(state.extra_ignore_dirs);
        std::string tok;
        while (std::getline(ss, tok, ',')) {
            // trim whitespace
            tok.erase(0, tok.find_first_not_of(" \t"));
            tok.erase(tok.find_last_not_of(" \t") + 1);
            if (!tok.empty()) opts.ignore_dirs.push_back(tok);
        }
    }
    {
        std::istringstream ss(state.extra_ignore_files);
        std::string tok;
        while (std::getline(ss, tok, ',')) {
            tok.erase(0, tok.find_first_not_of(" \t"));
            tok.erase(tok.find_last_not_of(" \t") + 1);
            if (!tok.empty()) opts.ignore_files.push_back(tok);
        }
    }

    state.tree_loaded = scan_directory(p, state.root_node, opts);

    if (!state.tree_loaded) {
        std::lock_guard<std::mutex> lk(state.log_mutex);
        state.log_lines.push_back("❌ Directory not found: " +
                                   std::string(state.path_buf));
        state.scroll_log = true;
    } else {
        std::vector<fs::path> sel;
        state.root_node.collect_selected(sel);

        std::lock_guard<std::mutex> lk(state.log_mutex);
        state.log_lines.push_back("Loaded: " + p.string());
        state.log_lines.push_back("  " + std::to_string(sel.size()) +
                                   " files found.");
        state.scroll_log = true;
    }
}

// ── Action: run snapshot ──────────────────────────────────────────────────────

void action_run_snapshot(AppState& state) {
    if (state.running.load()) return;
    if (!state.tree_loaded)  return;

    // Join previous worker if finished
    if (state.worker.joinable()) state.worker.join();

    {
        std::lock_guard<std::mutex> lk(state.log_mutex);
        state.log_lines.push_back("─── Starting snapshot ───");
        state.scroll_log = true;
    }
    state.last_result = {};
    state.running     = true;

    // Take a snapshot of the tree and options (worker runs in background)
    FileNode      root_copy = state.root_node;  // deep-copy by value
    fs::path      base_path = fs::path(state.path_buf);

    SnapshotOptions opts;
    opts.strip_comments = state.strip_comments;
    opts.add_line_nums  = state.add_line_nums;
    opts.strip_trailing = state.strip_trailing;
    opts.blank_lines    = static_cast<BlankLineMode>(state.blank_line_mode);
    opts.output_path    = state.out_path;

    state.worker = std::thread([&state, root_copy = std::move(root_copy),
                                 base_path, opts]() mutable
    {
        auto log_cb = [&state](std::string msg) {
            std::lock_guard<std::mutex> lk(state.log_mutex);
            state.log_lines.push_back(std::move(msg));
            state.scroll_log = true;
        };

        state.last_result = create_snapshot(root_copy, base_path, opts, log_cb);
        state.running = false;
    });
}