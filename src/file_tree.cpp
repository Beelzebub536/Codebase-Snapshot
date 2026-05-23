#include "file_tree.h"

#include <algorithm>
#include <cctype>

// ── Helpers ───────────────────────────────────────────────────────────────────

static std::string to_lower(std::string s) {
    for (char& c : s) c = (char)std::tolower((unsigned char)c);
    return s;
}

static bool vec_contains(const std::vector<std::string>& v, const std::string& s) {
    return std::find(v.begin(), v.end(), s) != v.end();
}

bool is_binary_extension(const std::string& ext) {
    return vec_contains(BINARY_EXTENSIONS, to_lower(ext));
}

bool is_config_extension(const std::string& ext) {
    return vec_contains(CONFIG_EXTENSIONS, to_lower(ext));
}

bool is_text_file(const fs::path& p, bool exclude_config) {
    std::string ext = to_lower(p.extension().string());
    if (is_binary_extension(ext)) return false;
    if (exclude_config && is_config_extension(ext)) return false;
    std::error_code ec;
    auto sz = fs::file_size(p, ec);
    if (ec || sz > MAX_FILE_BYTES) return false;
    return true;
}

// ── FileNode methods ──────────────────────────────────────────────────────────

CheckState FileNode::check_state() const {
    if (!is_dir) return checked ? CheckState::Checked : CheckState::Unchecked;

    bool any_on = false, any_off = false;
    for (const auto& child : children) {
        auto cs = child.check_state();
        if (cs == CheckState::Checked || cs == CheckState::Mixed) any_on = true;
        if (cs == CheckState::Unchecked || cs == CheckState::Mixed) any_off = true;
        if (any_on && any_off) return CheckState::Mixed;
    }
    return any_on ? CheckState::Checked : CheckState::Unchecked;
}

void FileNode::set_all(bool val) {
    checked = val;
    for (auto& child : children) child.set_all(val);
}

void FileNode::collect_selected(std::vector<fs::path>& out) const {
    if (!is_dir) {
        if (checked) out.push_back(path);
        return;
    }
    for (const auto& child : children) child.collect_selected(out);
}

// ── Directory scanner ─────────────────────────────────────────────────────────

static void scan_recursive(const fs::path&    dir,
                            FileNode&          node,
                            const ScanOptions& opts)
{
    std::error_code ec;
    std::vector<fs::directory_entry> entries;

    for (auto& de : fs::directory_iterator(dir, ec)) {
        entries.push_back(de);
    }

    // Sort: dirs first, then files, both alphabetically
    std::sort(entries.begin(), entries.end(),
        [](const fs::directory_entry& a, const fs::directory_entry& b) {
            bool a_dir = a.is_directory();
            bool b_dir = b.is_directory();
            if (a_dir != b_dir) return a_dir > b_dir;
            return a.path().filename() < b.path().filename();
        });

    for (auto& de : entries) {
        std::string fname = de.path().filename().string();

        // Skip hidden items
        if (!fname.empty() && fname[0] == '.') continue;

        if (de.is_directory(ec)) {
            if (vec_contains(opts.ignore_dirs, fname)) continue;

            FileNode child;
            child.name   = fname;
            child.path   = de.path();
            child.is_dir = true;
            scan_recursive(de.path(), child, opts);

            // Only add non-empty directories
            if (!child.children.empty()) {
                node.children.push_back(std::move(child));
            }
        } else if (de.is_regular_file(ec)) {
            if (vec_contains(opts.ignore_files, fname)) continue;
            if (!is_text_file(de.path(), opts.exclude_config)) continue;

            FileNode child;
            child.name = fname;
            child.path = de.path();
            child.is_dir = false;
            node.children.push_back(std::move(child));
        }
    }
}

bool scan_directory(const fs::path& root_path,
                    FileNode&       out,
                    const ScanOptions& opts)
{
    std::error_code ec;
    if (!fs::is_directory(root_path, ec)) return false;

    out = FileNode{};
    out.name   = root_path.filename().string();
    out.path   = root_path;
    out.is_dir = true;

    scan_recursive(root_path, out, opts);
    return true;
}
