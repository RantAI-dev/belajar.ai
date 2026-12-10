import { readFileSync } from "node:fs";

export type CapabilityLike = "ask" | "learn" | "practice";

export type KeyNeed = {
  readonly grade: number;
  readonly capability: CapabilityLike;
};

/** Process environment first, then the optional `--env-file`; the first value wins. */
export function loadEnvMap(envFile?: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(process.env)) {
    if (value !== undefined) out[key] = value;
  }
  if (envFile === undefined) return out;
  const raw = readFileSync(envFile, "utf8");
  for (const line of raw.split("\n")) {
    const trimmed = line.trim();
    if (trimmed.length === 0 || trimmed.startsWith("#")) continue;
    const eq = trimmed.indexOf("=");
    if (eq <= 0) continue;
    const key = trimmed.slice(0, eq).trim();
    const value = trimmed
      .slice(eq + 1)
      .trim()
      .replace(/^"(.*)"$/, "$1");
    if (out[key] === undefined) out[key] = value;
  }
  return out;
}

/** `5.ask=A,7.ask=B` -> {"5.ask": "A", "7.ask": "B"}. */
export function parseClientKeys(raw: string): Map<string, string> {
  const map = new Map<string, string>();
  for (const entry of raw.split(",")) {
    const trimmed = entry.trim();
    const eq = trimmed.indexOf("=");
    if (eq <= 0) continue;
    const key = trimmed.slice(0, eq).trim();
    const value = trimmed.slice(eq + 1).trim();
    if (key.length > 0 && value.length > 0) map.set(key, value);
  }
  return map;
}

export function resolveBaseUrl(env: Record<string, string>): string | undefined {
  const raw = env.EVAL_UPSTREAM_URL ?? env.PILOT_PUBLIC_URL ?? "http://127.0.0.1:18095";
  try {
    new URL(raw);
    return raw.replace(/\/$/, "");
  } catch {
    return undefined;
  }
}

/** The host only, for the run manifest: never a key, a path or the full environment. */
export function engineHostOf(baseUrl: string): string {
  try {
    return new URL(baseUrl).host;
  } catch {
    return "invalid";
  }
}

export function keyFor(
  keys: Map<string, string>,
  grade: number,
  capability: CapabilityLike,
): string | undefined {
  const key = keys.get(`${grade}.${capability}`);
  return key === undefined || key.length === 0 ? undefined : key;
}

export function missingKeys(
  needs: readonly KeyNeed[],
  keys: Map<string, string>,
): readonly string[] {
  const missing = new Set<string>();
  for (const need of needs) {
    const name = `${need.grade}.${need.capability}`;
    if (keyFor(keys, need.grade, need.capability) === undefined) missing.add(name);
  }
  return [...missing].sort();
}
