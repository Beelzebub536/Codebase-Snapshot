// Shapes of snapshot-server results (docs/protocol.md).

export interface Summary {
  output: string | null;
  files: number;
  lines: number;
  bytes: number;
  tokens: number;
  exact: boolean;
  model: string;
  contextWindow: number;
  percent: number;
  heaviest: { path: string; tokens: number }[];
  fileTokens: Record<string, number>;
  warnings: { path: string; message: string }[];
  text?: string;
}

export interface PreviewData {
  path: string;
  included: boolean;
  reason?: string;
  language?: string;
  text?: string;
  tokens?: number;
}

export interface Job {
  id: number;
  done: number;
  total: number;
}

/** 12345 -> "12,345" */
export const grouped = (n: number): string => n.toLocaleString("en-US");

/** 12345 -> "12.3k" */
export const short = (n: number): string => (n >= 1000 ? `${(n / 1000).toFixed(n >= 100_000 ? 0 : 1)}k` : String(n));
