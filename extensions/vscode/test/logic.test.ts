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

test("checking a folder sets it and clears overrides below it", () => {
  const before = { "src/a.rs": "exclude", "src/sub/b.rs": "include", "srcx/c.rs": "exclude" } as const;
  assert.deepEqual(toggle(before, "src", true), { src: "include", "srcx/c.rs": "exclude" });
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
