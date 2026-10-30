// VS Code settings -> a config layer (same keys as .snapshot.toml). Unset settings stay out, so the file decides.

const OUTPUT_KEYS: [setting: string, key: string][] = [
  ["format", "format"],
  ["model", "model"],
  ["keepComments", "keep_comments"],
  ["stripDocstrings", "strip_docstrings"],
  ["blankLines", "blank_lines"],
  ["lineNumbers", "line_numbers"],
];

export function layerFromSettings(get: (setting: string) => unknown): Record<string, Record<string, unknown>> {
  const layer: Record<string, Record<string, unknown>> = {};
  const put = (section: string, key: string, value: unknown) => {
    if (value === null || value === undefined) return;
    (layer[section] ??= {})[key] = value;
  };
  for (const [setting, key] of OUTPUT_KEYS) put("output", key, get(setting));
  put("filters", "max_size_kb", get("maxSizeKb"));
  return layer;
}
