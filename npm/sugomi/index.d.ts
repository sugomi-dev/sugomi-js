/** Where a command runs, and what it reads on stdin. */
export interface RunOptions {
  /** The root of the project; the current folder by default. */
  cwd?: string;
  input?: string;
}

export interface Finding {
  rule: string;
  level: "error" | "warn";
  file: string;
  line?: number;
  message: string;
  why?: string;
  decision?: string;
}

export interface Report {
  findings: Finding[];
  allowed?: Array<Finding & { reason: string }>;
  baseline?: { accepted: number; gone: number };
}

export interface CheckOptions {
  cwd?: string;
  /** One file, from the root of the project. */
  file?: string;
  /** The text the file would have; by default the file on disk. */
  text?: string;
  level?: "error" | "warn";
  paths?: string | string[];
  /** Only the findings in the files changed since this git ref. */
  since?: string;
  /** The day dated claims are judged on, YYYY-MM-DD. */
  asOf?: string;
}

export function binary(): string;
export function run(
  args: string[],
  options?: RunOptions,
): Promise<{ code: number; stdout: string; stderr: string }>;
/** Rejects with an Error whose `code` is the exit code, on exit code 2 only. */
export function json<T = unknown>(args: string[], options?: RunOptions): Promise<T>;
export function check(options?: CheckOptions): Promise<Report>;
export function impact(path: string, to: string, options?: RunOptions): Promise<unknown>;
export function orphans(options?: RunOptions & { glob?: string }): Promise<{
  folders: Array<{
    folder: string;
    files: number;
    insideOnly: number;
    outsideOnly: number;
    both: number;
    specsOnly: number;
    nobody: number;
    verdict: string | null;
  }>;
  files: Array<{ file: string; module: string; importedBy: string }>;
}>;
export function describe(path: string, options?: RunOptions): Promise<unknown>;
export function scaffold(path: string, options?: RunOptions): Promise<unknown>;
export function decisions(id?: string, options?: RunOptions): Promise<unknown>;
export function dead(options?: RunOptions): Promise<unknown>;
