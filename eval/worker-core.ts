import { asRecord } from "./http";

/** A run the server handed to this worker. */
export type ClaimedRun = { readonly id: string; readonly kind: "smoke" | "golden" };

export type WorkerCheck = { readonly name: string; readonly passed: boolean; readonly detail: string };

export type WorkerCase = {
  readonly caseId: string;
  readonly capability: string;
  readonly category: string;
  readonly grade: number;
  readonly status: "pass" | "fail" | "infra";
  readonly elapsedMs: number;
  readonly reason: string | null;
  readonly preview: string;
  readonly checks: readonly WorkerCheck[];
};

/** The body of `PUT /v1/eval/worker/runs/{id}`. */
export type FinishBody = {
  readonly succeeded: boolean;
  readonly gitCommit: string | null;
  readonly engineHost: string | null;
  readonly timedOut: boolean;
  readonly error: string | null;
  readonly cases: readonly WorkerCase[];
};

// The server's limits; a longer text is cut here rather than rejected there.
const SHORT_MAX = 200;
const PREVIEW_MAX = 4000;
const DETAIL_MAX = 2000;

function cut(text: string, max: number): string {
  const chars = Array.from(text);
  return chars.length <= max ? text : `${chars.slice(0, max - 1).join("")}…`;
}

function text(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

/** The first commit hash in a deploy note such as "server+web: 47f5b3e feat/x"; "" when none. */
export function commitFrom(note: string): string {
  return note.match(/\b[0-9a-f]{7,40}\b/)?.[0] ?? "";
}

export function parseClaim(body: unknown): ClaimedRun | undefined {
  const rec = asRecord(body);
  if (rec === undefined || typeof rec.id !== "string") return undefined;
  if (rec.kind !== "smoke" && rec.kind !== "golden") return undefined;
  return { id: rec.id, kind: rec.kind };
}

/** The runner's arguments for a claimed run; the env file holds the engine URL and keys. */
export function runnerArgs(kind: ClaimedRun["kind"], envFile: string, outDir: string): string[] {
  return [...(kind === "smoke" ? ["--smoke"] : []), "--env-file", envFile, "--out", outDir];
}

function toCase(value: unknown): WorkerCase | undefined {
  const rec = asRecord(value);
  if (rec === undefined) return undefined;
  const id = text(rec.id);
  const status = rec.status;
  if (id === undefined || (status !== "pass" && status !== "fail" && status !== "infra")) {
    return undefined;
  }
  const checks: WorkerCheck[] = [];
  if (Array.isArray(rec.checks)) {
    for (const raw of rec.checks) {
      const check = asRecord(raw);
      const name = check === undefined ? undefined : text(check.name);
      if (check === undefined || name === undefined) continue;
      checks.push({
        name: cut(name, SHORT_MAX),
        passed: check.passed === true,
        detail: cut(text(check.detail) ?? "", DETAIL_MAX),
      });
    }
  }
  const reason = text(rec.reason);
  return {
    caseId: cut(id, SHORT_MAX),
    capability: text(rec.capability) ?? "",
    category: cut(text(rec.category) ?? "-", SHORT_MAX),
    grade: typeof rec.grade === "number" ? rec.grade : 0,
    status,
    elapsedMs: typeof rec.elapsedMs === "number" ? Math.max(0, Math.round(rec.elapsedMs)) : 0,
    reason: reason === undefined ? null : cut(reason, DETAIL_MAX),
    preview: cut(text(rec.preview) ?? "", PREVIEW_MAX),
    checks,
  };
}

/**
 * What to report from the runner's output. A run that wrote its report succeeded, even when cases
 * failed; a run that wrote none failed, and `error` names the exit code, never the runner's text.
 */
export function finishBody(
  manifest: unknown,
  report: unknown,
  exitCode: number | null,
  failure?: string,
): FinishBody {
  const m = asRecord(manifest);
  if (m === undefined || !Array.isArray(report)) {
    return {
      succeeded: false,
      gitCommit: null,
      engineHost: null,
      timedOut: false,
      error:
        failure ?? (exitCode === 2 ? "runner_config_error" : `runner_exit_${exitCode ?? "signal"}`),
      cases: [],
    };
  }
  const cases = report.map(toCase).filter((c): c is WorkerCase => c !== undefined);
  const gitCommit = text(m.gitCommit);
  const engineHost = text(m.engineHost);
  return {
    succeeded: true,
    gitCommit: gitCommit === undefined ? null : cut(gitCommit, SHORT_MAX),
    engineHost: engineHost === undefined ? null : cut(engineHost, SHORT_MAX),
    timedOut: m.timedOut === true,
    error: null,
    cases,
  };
}
