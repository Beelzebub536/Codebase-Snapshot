import { describe, expect, test } from "vitest";
import { flatten, heavyFiles, reasonText, windowOf, type TreeNode } from "../src/lib/tree";
import { addRecent } from "../src/lib/recent";
import { loadProject, saveProject } from "../src/lib/settings";

const n = (path: string, isDir = false): TreeNode => ({ path, name: path.split("/").pop()!, isDir, state: "checked" });

describe("tree", () => {
  test("flatten respects expanded folders and depth", () => {
    const roots = [n("src", true), n("README.md")];
    const children = new Map([
      ["src", [n("src/a.rs"), n("src/lib", true)]],
      ["src/lib", [n("src/lib/b.rs")]],
    ]);
    const rows = flatten(roots, children, new Set(["src"]));
    expect(rows.map((r) => [r.node.path, r.depth, r.expanded])).toEqual([
      ["src", 0, true],
      ["src/a.rs", 1, false],
      ["src/lib", 1, false],
      ["README.md", 0, false],
    ]);
    const deeper = flatten(roots, children, new Set(["src", "src/lib"]));
    expect(deeper.map((r) => r.node.path)).toContain("src/lib/b.rs");
  });

  test("an expanded folder whose children are not loaded yet shows no rows below it", () => {
    expect(flatten([n("src", true)], new Map(), new Set(["src"])).length).toBe(1);
  });

  test("window slices 10,000 rows down to what is visible", () => {
    const w = windowOf(10_000, 28 * 5000, 600, 28);
    expect(w.start).toBeGreaterThan(4980);
    expect(w.end - w.start).toBeLessThanOrEqual(40);
    expect(w.start).toBeLessThanOrEqual(5000);
    expect(w.end).toBeGreaterThanOrEqual(5000 + Math.ceil(600 / 28));
  });

  test("window clamps at both ends", () => {
    expect(windowOf(10, 0, 600, 28)).toEqual({ start: 0, end: 10 });
    const end = windowOf(100, 99_999, 600, 28);
    expect(end.end).toBe(100);
    expect(end.start).toBeGreaterThanOrEqual(0);
  });
});

describe("recent projects", () => {
  test("newest first, no duplicates, at most 8", () => {
    let list: string[] = [];
    for (let i = 0; i < 10; i++) list = addRecent(list, `C:/p${i}`);
    list = addRecent(list, "C:/p5");
    expect(list[0]).toBe("C:/p5");
    expect(list.length).toBe(8);
    expect(new Set(list).size).toBe(8);
  });
});

describe("project settings", () => {
  test("options and overrides round-trip per project", () => {
    const mem = new Map<string, string>();
    const store = {
      getItem: (k: string) => mem.get(k) ?? null,
      setItem: (k: string, v: string) => void mem.set(k, v),
    };
    saveProject("C:/a", { options: { format: "xml" }, overrides: { src: "exclude" } }, store);
    expect(loadProject("C:/a", store)).toEqual({ options: { format: "xml" }, overrides: { src: "exclude" } });
    expect(loadProject("C:/b", store)).toEqual({ options: {}, overrides: {} });
  });

  test("broken or blocked storage falls back to defaults", () => {
    const store = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
    };
    expect(loadProject("C:/a", store)).toEqual({ options: {}, overrides: {} });
    expect(() => saveProject("C:/a", { options: {}, overrides: {} }, store)).not.toThrow();
  });
});

describe("reason text", () => {
  const node = (path: string, state: TreeNode["state"], reason?: string): TreeNode => ({ path, name: path, isDir: false, state, reason });
  test("drops the CLI's backticks", () => {
    expect(reasonText(node("node_modules", "unchecked", "default ignore (`node_modules/`)"))).toBe("default ignore (node_modules/)");
  });
  test("names user choices in plain words", () => {
    expect(reasonText(node("src/a.rs", "unchecked", "user override on src/a.rs"))).toBe("unchecked by you");
    expect(reasonText(node("src/a.rs", "unchecked", "user override on src"))).toBe("in a folder you unchecked");
    expect(reasonText(node("a.log", "checked", "user override on a.log (rule: ignored by .gitignore (`*.log`))"))).toBe(
      "added by you, normally ignored by .gitignore (*.log)",
    );
    expect(reasonText(node("a.rs", "checked", "user override on a.rs"))).toBeUndefined();
  });
});

describe("heavy files", () => {
  test("only files over 5% of the total, and only in projects with more than 10 files", () => {
    const heaviest = [
      { path: "big.rs", tokens: 600 },
      { path: "mid.rs", tokens: 40 },
    ];
    expect([...heavyFiles(heaviest, 1000, 50)]).toEqual(["big.rs"]);
    expect([...heavyFiles(heaviest, 1000, 5)]).toEqual([]);
  });
});
