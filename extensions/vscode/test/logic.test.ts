import { test } from "node:test";
import * as assert from "node:assert/strict";
import { layerFromSettings } from "../src/settings";
import { toggle } from "../src/selection";

test("unset settings leave the layer empty so .snapshot.toml decides", () => {
  assert.deepEqual(layerFromSettings(() => null), {});
});

test("settings map onto config keys", () => {
  const values: Record<string, unknown> = {
    format: "xml",
    model: "claude",
    keepComments: true,
    stripDocstrings: false,
    blankLines: "remove",
    lineNumbers: true,
    maxSizeKb: 50,
  };
  assert.deepEqual(layerFromSettings((k) => values[k] ?? null), {
    output: {
      format: "xml",
      model: "claude",
      keep_comments: true,
      strip_docstrings: false,
      blank_lines: "remove",
      line_numbers: true,
    },
    filters: { max_size_kb: 50 },
  });
});

test("toggling a folder decides it and clears overrides below it", () => {
  const before = { "src/a.rs": "exclude", "src/sub/b.rs": "include", "srcx/c.rs": "exclude" } as const;
  assert.deepEqual(toggle(before, "src", true), { "srcx/c.rs": "exclude" });
  assert.deepEqual(toggle(before, "src", false), { src: "exclude", "srcx/c.rs": "exclude" });
});

test("checking a file again forgets the choice instead of forcing the file in", () => {
  assert.deepEqual(toggle({ "a.rs": "exclude" }, "a.rs", true, "user override on a.rs"), {});
  assert.deepEqual(toggle({}, "a.rs", true, null), {}); // the server sends null for "no reason"
  // ruled out by .gitignore, or inside an unchecked folder: the choice must be stored
  assert.deepEqual(toggle({}, "a.log", true, "ignored by .gitignore (`*.log`)"), { "a.log": "include" });
  assert.deepEqual(toggle({ "a.log": "exclude" }, "a.log", true, "user override on a.log (rule: ignored by x)"), { "a.log": "include" });
  assert.deepEqual(toggle({ src: "exclude" }, "src/a.rs", true, "user override on src"), { src: "exclude", "src/a.rs": "include" });
});

test("unchecking a file excludes just that file", () => {
  assert.deepEqual(toggle({}, "src/a.rs", false), { "src/a.rs": "exclude" });
});

test("desktop-only keys map onto scan and output", () => {
  const values: Record<string, unknown> = { includeHidden: false, useIgnoreFiles: false, tree: false, whatChanged: true };
  assert.deepEqual(layerFromSettings((k) => values[k] ?? null), {
    output: { tree: false, what_changed: true },
    scan: { include_hidden: false, use_ignore_files: false },
  });
});
