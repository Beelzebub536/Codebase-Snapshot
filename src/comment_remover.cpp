#include "comment_remover.h"

#include <tree_sitter/api.h>

#include <algorithm>
#include <cstring>
#include <string>
#include <unordered_map>
#include <vector>

// ── Tree-sitter grammar declarations ─────────────────────────────────────────
// Each grammar is a separate compiled C library linked at build time.

extern "C" {
    const TSLanguage* tree_sitter_python(void);
    const TSLanguage* tree_sitter_javascript(void);
    const TSLanguage* tree_sitter_typescript(void);
    const TSLanguage* tree_sitter_tsx(void);
    const TSLanguage* tree_sitter_c(void);
    const TSLanguage* tree_sitter_cpp(void);
    const TSLanguage* tree_sitter_go(void);
    const TSLanguage* tree_sitter_rust(void);
    const TSLanguage* tree_sitter_java(void);
    const TSLanguage* tree_sitter_c_sharp(void);
    const TSLanguage* tree_sitter_css(void);
    const TSLanguage* tree_sitter_html(void);
    const TSLanguage* tree_sitter_bash(void);
    const TSLanguage* tree_sitter_ruby(void);
    const TSLanguage* tree_sitter_php(void);
}

// ── LangDef ───────────────────────────────────────────────────────────────────

struct LangDef {
    const TSLanguage* (*get_lang)();

    // tree-sitter query string: everything captured as @comment will be removed.
    // We use pattern alternation [ … ] to capture multiple node types at once.
    const char* query;
};

// ── Query strings ─────────────────────────────────────────────────────────────

// Python: # comments AND module/class/function-level docstrings
static const char* QUERY_PYTHON = R"ts(
(comment) @comment

; Module-level docstring (first statement of a module)
(module . (expression_statement (string) @comment))

; Class-level docstring
(class_definition
    body: (block . (expression_statement (string) @comment)))

; Function/method docstrings (sync and async)
(function_definition
    body: (block . (expression_statement (string) @comment)))
(decorated_definition
    (function_definition
        body: (block . (expression_statement (string) @comment))))
)ts";

// C-family (JS, TS, C, C++, Java, C#, Go, PHP): // and /* */
// tree-sitter uses a unified "comment" node for all comment types in these grammars.
static const char* QUERY_C_STYLE = R"ts(
(comment) @comment
)ts";

// Rust: named line_comment and block_comment
static const char* QUERY_RUST = R"ts(
[
  (line_comment)
  (block_comment)
] @comment
)ts";

// HTML: <!-- --> HTML comments; script/style blocks handled separately below
static const char* QUERY_HTML = R"ts(
(comment) @comment
)ts";

// CSS / SCSS: /* */ block comments
static const char* QUERY_CSS = R"ts(
(comment) @comment
)ts";

// Bash / Shell: # comments
static const char* QUERY_BASH = R"ts(
(comment) @comment
)ts";

// Ruby: # comments and =begin/=end block comments
static const char* QUERY_RUBY = R"ts(
[
  (comment)
  (heredoc_body)
] @comment
)ts";

// ── Language registry ─────────────────────────────────────────────────────────

static const std::unordered_map<std::string, LangDef> REGISTRY = {
    {".py",    {tree_sitter_python,     QUERY_PYTHON}},
    {".js",    {tree_sitter_javascript, QUERY_C_STYLE}},
    {".jsx",   {tree_sitter_javascript, QUERY_C_STYLE}},
    {".ts",    {tree_sitter_typescript, QUERY_C_STYLE}},
    {".tsx",   {tree_sitter_tsx,        QUERY_C_STYLE}},
    {".c",     {tree_sitter_c,          QUERY_C_STYLE}},
    {".h",     {tree_sitter_c,          QUERY_C_STYLE}},
    {".cpp",   {tree_sitter_cpp,        QUERY_C_STYLE}},
    {".hpp",   {tree_sitter_cpp,        QUERY_C_STYLE}},
    {".cc",    {tree_sitter_cpp,        QUERY_C_STYLE}},
    {".go",    {tree_sitter_go,         QUERY_C_STYLE}},
    {".rs",    {tree_sitter_rust,       QUERY_RUST}},
    {".java",  {tree_sitter_java,       QUERY_C_STYLE}},
    {".cs",    {tree_sitter_c_sharp,    QUERY_C_STYLE}},
    {".css",   {tree_sitter_css,        QUERY_CSS}},
    {".scss",  {tree_sitter_css,        QUERY_CSS}},
    {".html",  {tree_sitter_html,       QUERY_HTML}},
    {".htm",   {tree_sitter_html,       QUERY_HTML}},
    {".sh",    {tree_sitter_bash,       QUERY_BASH}},
    {".bash",  {tree_sitter_bash,       QUERY_BASH}},
    {".rb",    {tree_sitter_ruby,       QUERY_RUBY}},
    {".php",   {tree_sitter_php,        QUERY_C_STYLE}},
    {".kt",    {tree_sitter_java,       QUERY_C_STYLE}},  // Kotlin ≈ Java comment syntax
    {".swift", {tree_sitter_c,          QUERY_C_STYLE}},  // Swift ≈ C comment syntax
};

// ── Core stripping logic ──────────────────────────────────────────────────────

static std::string strip_with_query(const std::string& source,
                                    const TSLanguage*  lang,
                                    const char*        query_str)
{
    // ── Parse ─────────────────────────────────────────────────────────────────
    TSParser* parser = ts_parser_new();
    ts_parser_set_language(parser, lang);

    TSTree* tree = ts_parser_parse_string(
        parser, nullptr,
        source.c_str(), (uint32_t)source.size());
    TSNode root = ts_tree_root_node(tree);

    // ── Compile query ─────────────────────────────────────────────────────────
    uint32_t     err_offset = 0;
    TSQueryError err_type   = TSQueryErrorNone;
    TSQuery* query = ts_query_new(
        lang,
        query_str, (uint32_t)std::strlen(query_str),
        &err_offset, &err_type);

    if (!query || err_type != TSQueryErrorNone) {
        // Query failed — return source unchanged, clean up
        ts_tree_delete(tree);
        ts_parser_delete(parser);
        return source;
    }

    // ── Execute query: collect byte ranges to erase ───────────────────────────
    TSQueryCursor* cursor = ts_query_cursor_new();
    ts_query_cursor_exec(cursor, query, root);

    std::vector<std::pair<uint32_t, uint32_t>> ranges; // [start, end) byte pairs
    TSQueryMatch match;
    uint32_t     capture_idx = 0;

    while (ts_query_cursor_next_capture(cursor, &match, &capture_idx)) {
        TSNode node  = match.captures[capture_idx].node;
        uint32_t sb  = ts_node_start_byte(node);
        uint32_t eb  = ts_node_end_byte(node);
        if (sb < eb) ranges.push_back({sb, eb});
    }

    // Sort and merge overlapping/adjacent ranges
    std::sort(ranges.begin(), ranges.end());
    std::vector<std::pair<uint32_t, uint32_t>> merged;
    for (auto& r : ranges) {
        if (!merged.empty() && r.first <= merged.back().second) {
            merged.back().second = std::max(merged.back().second, r.second);
        } else {
            merged.push_back(r);
        }
    }

    // ── Build result ──────────────────────────────────────────────────────────
    // For every erased span, replace the content with nothing, but preserve
    // any embedded '\n' characters so that downstream line numbering stays
    // consistent with the original file.
    std::string result;
    result.reserve(source.size());
    uint32_t pos = 0;

    for (auto& [start, end] : merged) {
        if (start < pos) continue;             // already consumed (shouldn't happen after merge)
        result.append(source, pos, start - pos); // verbatim before the comment
        // Preserve newlines inside the erased span
        for (uint32_t i = start; i < end && i < (uint32_t)source.size(); ++i) {
            if (source[i] == '\n') result += '\n';
        }
        pos = end;
    }
    result.append(source, pos, source.size() - pos);

    // ── Cleanup ───────────────────────────────────────────────────────────────
    ts_query_cursor_delete(cursor);
    ts_query_delete(query);
    ts_tree_delete(tree);
    ts_parser_delete(parser);

    return result;
}

// ── Public API ────────────────────────────────────────────────────────────────

std::string remove_comments(const std::string& source, const std::string& ext)
{
    auto it = REGISTRY.find(ext);
    if (it == REGISTRY.end()) return source;   // unknown extension — pass through

    const LangDef& def = it->second;
    return strip_with_query(source, def.get_lang(), def.query);
}
