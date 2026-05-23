#pragma once
#include <string>

// Remove comments from `source` using tree-sitter.
// `ext` is the lowercase file extension including the dot (e.g. ".py", ".ts").
// If no grammar is registered for the extension, the source is returned unchanged.
//
// Newlines inside removed comment spans are preserved so that line numbers in
// the output still correspond to the original file.
std::string remove_comments(const std::string& source, const std::string& ext);
