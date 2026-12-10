import type { Capability } from "./types";

export type RunnerOptions = {
  readonly dataset: string;
  readonly envFile?: string;
  readonly only?: Capability;
  readonly idPrefix?: string;
  readonly limit?: number;
  readonly delayMs: number;
  readonly outDir?: string;
  readonly smoke: boolean;
  readonly timeoutMs: number;
};

export type MultimodalOptions = {
  readonly envFile?: string;
  readonly outDir?: string;
  readonly delayMs: number;
  readonly limit?: number;
  readonly buckets?: readonly string[];
  readonly timeoutMs: number;
};

export type ParseResult<T> = { readonly ok: true; readonly value: T } | {
  readonly ok: false;
  readonly error: string;
};

export type RunnerDefaults = {
  readonly dataset: string;
  readonly delayMs: number;
  readonly timeoutMs: number;
};

const CAPABILITIES: readonly Capability[] = ["ask", "learn", "practice"];

function isCapability(value: string): value is Capability {
  return (CAPABILITIES as readonly string[]).includes(value);
}

function parseInteger(raw: string, flag: string, min: number): number | string {
  if (!/^\d+$/.test(raw)) return `${flag} needs a whole number, got "${raw}"`;
  const value = Number(raw);
  if (!Number.isSafeInteger(value) || value < min) {
    return `${flag} needs a whole number >= ${min}, got "${raw}"`;
  }
  return value;
}

export function parseRunnerArgs(
  argv: readonly string[],
  defaults: RunnerDefaults,
): ParseResult<RunnerOptions> {
  let dataset = defaults.dataset;
  let envFile: string | undefined;
  let only: Capability | undefined;
  let idPrefix: string | undefined;
  let limit: number | undefined;
  let delayMs = defaults.delayMs;
  let outDir: string | undefined;
  let smoke = false;
  let timeoutMs = defaults.timeoutMs;

  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    const next = argv[i + 1];
    if (a === undefined) continue;
    if (a === "--smoke") {
      smoke = true;
    } else if (a === "--dataset") {
      if (next === undefined) return { ok: false, error: "--dataset needs a path" };
      dataset = next;
      i += 1;
    } else if (a === "--env-file") {
      if (next === undefined) return { ok: false, error: "--env-file needs a path" };
      envFile = next;
      i += 1;
    } else if (a === "--only") {
      if (next === undefined || !isCapability(next)) {
        return { ok: false, error: "--only needs one of: ask, learn, practice" };
      }
      only = next;
      i += 1;
    } else if (a === "--id") {
      if (next === undefined || next.trim().length === 0) {
        return { ok: false, error: "--id needs an id prefix" };
      }
      idPrefix = next;
      i += 1;
    } else if (a === "--limit") {
      if (next === undefined) return { ok: false, error: "--limit needs a number" };
      const parsed = parseInteger(next, "--limit", 1);
      if (typeof parsed === "string") return { ok: false, error: parsed };
      limit = parsed;
      i += 1;
    } else if (a === "--delay-ms") {
      if (next === undefined) return { ok: false, error: "--delay-ms needs a number" };
      const parsed = parseInteger(next, "--delay-ms", 0);
      if (typeof parsed === "string") return { ok: false, error: parsed };
      delayMs = parsed;
      i += 1;
    } else if (a === "--timeout-ms") {
      if (next === undefined) return { ok: false, error: "--timeout-ms needs a number" };
      const parsed = parseInteger(next, "--timeout-ms", 1);
      if (typeof parsed === "string") return { ok: false, error: parsed };
      timeoutMs = parsed;
      i += 1;
    } else if (a === "--out") {
      if (next === undefined || next.trim().length === 0) {
        return { ok: false, error: "--out needs a non-empty directory" };
      }
      outDir = next;
      i += 1;
    } else {
      return { ok: false, error: `unknown argument: ${a}` };
    }
  }

  if (smoke && (only !== undefined || idPrefix !== undefined || limit !== undefined)) {
    return { ok: false, error: "--smoke runs the fixed SMOKE_IDS list; drop --only/--id/--limit" };
  }
  if (smoke && dataset !== defaults.dataset) {
    return { ok: false, error: "--smoke reads the v1 golden set; drop --dataset" };
  }

  return {
    ok: true,
    value: {
      dataset,
      ...(envFile === undefined ? {} : { envFile }),
      ...(only === undefined ? {} : { only }),
      ...(idPrefix === undefined ? {} : { idPrefix }),
      ...(limit === undefined ? {} : { limit }),
      delayMs,
      ...(outDir === undefined ? {} : { outDir }),
      smoke,
      timeoutMs,
    },
  };
}

export function parseMultimodalArgs(argv: readonly string[]): ParseResult<MultimodalOptions> {
  let envFile: string | undefined;
  let outDir: string | undefined;
  let delayMs = 500;
  let limit: number | undefined;
  let buckets: readonly string[] | undefined;
  let timeoutMs = 120000;

  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    const next = argv[i + 1];
    if (a === undefined) continue;
    if (a === "--env-file") {
      if (next === undefined) return { ok: false, error: "--env-file needs a path" };
      envFile = next;
      i += 1;
    } else if (a === "--out") {
      if (next === undefined) return { ok: false, error: "--out needs a directory" };
      if (next.trim().length === 0) return { ok: false, error: "--out needs a directory" };
      outDir = next;
      i += 1;
    } else if (a === "--delay-ms") {
      if (next === undefined) return { ok: false, error: "--delay-ms needs a number" };
      const parsed = parseInteger(next, "--delay-ms", 0);
      if (typeof parsed === "string") return { ok: false, error: parsed };
      delayMs = parsed;
      i += 1;
    } else if (a === "--limit") {
      if (next === undefined) return { ok: false, error: "--limit needs a number" };
      const parsed = parseInteger(next, "--limit", 1);
      if (typeof parsed === "string") return { ok: false, error: parsed };
      limit = parsed;
      i += 1;
    } else if (a === "--bucket") {
      if (next === undefined || next.trim().length === 0) {
        return { ok: false, error: "--bucket needs one or more bucket names" };
      }
      buckets = next
        .split(",")
        .map((s) => s.trim())
        .filter((s) => s.length > 0);
      i += 1;
    } else if (a === "--timeout-ms") {
      if (next === undefined) return { ok: false, error: "--timeout-ms needs a number" };
      const parsed = parseInteger(next, "--timeout-ms", 1);
      if (typeof parsed === "string") return { ok: false, error: parsed };
      timeoutMs = parsed;
      i += 1;
    } else {
      return { ok: false, error: `unknown argument: ${a}` };
    }
  }

  return {
    ok: true,
    value: {
      ...(envFile === undefined ? {} : { envFile }),
      ...(outDir === undefined ? {} : { outDir }),
      delayMs,
      ...(limit === undefined ? {} : { limit }),
      ...(buckets === undefined ? {} : { buckets }),
      timeoutMs,
    },
  };
}
