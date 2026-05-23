#include "snapshot.h"
#include "comment_remover.h"

#include <algorithm>
#include <cctype>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

// ── Line processing utilities ─────────────────────────────────────────────────

static std::string rstrip(std::string s) {
    auto it = std::find_if(s.rbegin(), s.rend(),
        [](unsigned char c){ return !std::isspace(c); });
    s.erase(it.base(), s.end());
    return s;
}

static std::vector<std::string> process_lines(const std::string& source,
                                               const SnapshotOptions& opts)
{
    std::vector<std::string> lines;
    {
        std::istringstream ss(source);
        std::string line;
        while (std::getline(ss, line)) {
            if (opts.strip_trailing) line = rstrip(line);
            lines.push_back(std::move(line));
        }
    }

    switch (opts.blank_lines) {
        case BlankLineMode::Keep:
            return lines;

        case BlankLineMode::Collapse: {
            std::vector<std::string> out;
            bool prev_blank = false;
            for (auto& l : lines) {
                bool blank = l.empty() || std::all_of(l.begin(), l.end(),
                    [](unsigned char c){ return std::isspace(c); });
                if (blank) {
                    if (!prev_blank) out.emplace_back("");
                    prev_blank = true;
                } else {
                    out.push_back(l);
                    prev_blank = false;
                }
            }
            return out;
        }

        case BlankLineMode::RemoveAll: {
            std::vector<std::string> out;
            for (auto& l : lines) {
                bool blank = l.empty() || std::all_of(l.begin(), l.end(),
                    [](unsigned char c){ return std::isspace(c); });
                if (!blank) out.push_back(l);
            }
            return out;
        }
    }
    return lines; // unreachable
}

// ── ASCII directory tree builder ──────────────────────────────────────────────

static void build_tree_lines(const FileNode& node,
                              const std::string& prefix,
                              std::vector<std::string>& out)
{
    for (std::size_t i = 0; i < node.children.size(); ++i) {
        const auto& child   = node.children[i];
        bool        is_last = (i == node.children.size() - 1);
        std::string connector = is_last ? "\xE2\x94\x94\xE2\x94\x80\xE2\x94\x80 "  // └──
                                        : "\xE2\x94\x9C\xE2\x94\x80\xE2\x94\x80 "; // ├──
        out.push_back(prefix + connector + child.name);
        if (child.is_dir) {
            std::string ext = is_last ? "    " : "\xE2\x94\x82   "; // │
            build_tree_lines(child, prefix + ext, out);
        }
    }
}

static std::string build_tree(const FileNode& root) {
    std::vector<std::string> lines;
    lines.push_back(root.name);
    build_tree_lines(root, "", lines);
    std::string result;
    for (auto& l : lines) { result += l; result += '\n'; }
    return result;
}

// ── Main snapshot generator ───────────────────────────────────────────────────

SnapshotResult create_snapshot(
    const FileNode&           root,
    const fs::path&           base_path,
    const SnapshotOptions&    opts,
    std::function<void(std::string)> log_cb)
{
    auto log = [&](std::string msg) {
        if (log_cb) log_cb(std::move(msg));
    };

    SnapshotResult result;

    std::ofstream out(opts.output_path, std::ios::out | std::ios::trunc);
    if (!out.is_open()) {
        result.error_msg = "Cannot open output file: " + opts.output_path;
        return result;
    }

    // ── Header + directory tree ───────────────────────────────────────────────
    out << "CODEBASE STRUCTURE\n";
    out << std::string(80, '=') << "\n\n";
    out << build_tree(root) << "\n\n";

    // ── Process each selected file ────────────────────────────────────────────
    std::vector<fs::path> selected;
    root.collect_selected(selected);
    std::sort(selected.begin(), selected.end()); // deterministic order

    for (const auto& file_path : selected) {
        std::string ext = file_path.extension().string();
        for (char& c : ext) c = (char)std::tolower((unsigned char)c);

        std::string rel;
        std::error_code ec;
        auto rp = fs::relative(file_path, base_path, ec);
        rel = ec ? file_path.string() : rp.string();

        // ── Read ──────────────────────────────────────────────────────────────
        std::ifstream fin(file_path, std::ios::in);
        if (!fin.is_open()) {
            log("  skip (unreadable): " + rel);
            continue;
        }
        std::string content((std::istreambuf_iterator<char>(fin)),
                             std::istreambuf_iterator<char>());
        fin.close();

        // ── Strip comments ────────────────────────────────────────────────────
        if (opts.strip_comments) {
            content = remove_comments(content, ext);
        }

        // ── Line processing ───────────────────────────────────────────────────
        auto lines = process_lines(content, opts);

        // Skip files that are empty after processing
        bool has_content = std::any_of(lines.begin(), lines.end(),
            [](const std::string& l) {
                return !l.empty() && !std::all_of(l.begin(), l.end(),
                    [](unsigned char c){ return std::isspace(c); });
            });
        if (!has_content) {
            log("  skip (empty after processing): " + rel);
            continue;
        }

        // ── Write to output ───────────────────────────────────────────────────
        out << "\nFILE: " << rel << '\n';
        int idx = 1;
        for (const auto& line : lines) {
            if (opts.add_line_nums) {
                char buf[8];
                std::snprintf(buf, sizeof(buf), "%4d: ", idx++);
                out << buf;
            }
            out << line << '\n';
        }

        result.total_files++;
        result.total_lines += (int)lines.size();
        log("  processed: " + rel + " (" + std::to_string(lines.size()) + " lines)");
    }

    out.close();

    log("\n✅  Snapshot saved → " + opts.output_path);
    log("   Files : " + std::to_string(result.total_files));
    log("   Lines : " + std::to_string(result.total_lines));

    result.success = true;
    return result;
}
