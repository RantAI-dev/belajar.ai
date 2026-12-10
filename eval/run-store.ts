import { execFileSync } from "node:child_process";
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { asRecord } from "./http";
import type { CaseStatus, RunEvent } from "./types";

export type RunCounts = {
  readonly total: number;
  readonly pass: number;
  readonly fail: number;
  readonly infra: number;
};

export type RunManifest = {
  readonly runner: string;
  readonly gitCommit: string | null;
  readonly startedAt: string;
  readonly endedAt: string;
  readonly args: readonly string[];
  readonly engineHost: string;
  readonly caseCount: number;
  readonly counts: RunCounts;
  readonly deadlineMs?: number;
  readonly timedOut?: boolean;
};

export function utcStamp(now: Date): string {
  return `${now.toISOString().slice(0, 19).replace(/:/g, "-")}Z`;
}

export function defaultRunDir(runsRoot: string, runner: string, now: Date): string {
  return join(runsRoot, `${utcStamp(now)}-${runner}`);
}

export function gitCommit(cwd?: string): string | null {
  try {
    const sha = execFileSync("git", ["rev-parse", "HEAD"], {
      cwd: cwd ?? process.cwd(),
      encoding: "utf8",
    }).trim();
    return sha.length === 0 ? null : sha;
  } catch {
    return null;
  }
}

export function countStatuses(events: readonly RunEvent[]): RunCounts {
  let pass = 0;
  let fail = 0;
  let infra = 0;
  for (const event of events) {
    if (event.status === "pass") pass += 1;
    else if (event.status === "fail") fail += 1;
    else infra += 1;
  }
  return { total: events.length, pass, fail, infra };
}

export function makeManifest(input: {
  readonly runner: string;
  readonly gitCommit: string | null;
  readonly startedAt: string;
  readonly endedAt: string;
  readonly args: readonly string[];
  readonly engineHost: string;
  readonly events: readonly RunEvent[];
  readonly deadlineMs?: number;
  readonly timedOut?: boolean;
}): RunManifest {
  return {
    runner: input.runner,
    gitCommit: input.gitCommit,
    startedAt: input.startedAt,
    endedAt: input.endedAt,
    args: input.args,
    engineHost: input.engineHost,
    caseCount: input.events.length,
    counts: countStatuses(input.events),
    ...(input.deadlineMs === undefined ? {} : { deadlineMs: input.deadlineMs }),
    ...(input.timedOut === undefined ? {} : { timedOut: input.timedOut }),
  };
}

export function createRunDir(dir: string): void {
  mkdirSync(dir, { recursive: true });
}

/** Append one outcome now: a run that crashes later still leaves every finished case behind. */
export function appendRunEvent(dir: string, event: RunEvent): void {
  appendFileSync(join(dir, "events.jsonl"), `${JSON.stringify(event)}\n`);
}

export function writeManifest(dir: string, manifest: RunManifest): void {
  writeFileSync(join(dir, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
}

export function writeReportFiles(dir: string, reportJson: unknown, reportMd: string): void {
  writeFileSync(join(dir, "report.json"), `${JSON.stringify(reportJson, null, 2)}\n`);
  writeFileSync(join(dir, "report.md"), reportMd);
}

function isStatus(value: unknown): value is CaseStatus {
  return value === "pass" || value === "fail" || value === "infra";
}

/** Reads `events.jsonl`; a malformed line is skipped so one bad write cannot hide a run. */
export function readRunEvents(dir: string): readonly RunEvent[] {
  const raw = readFileSync(join(dir, "events.jsonl"), "utf8");
  const events: RunEvent[] = [];
  for (const line of raw.split("\n")) {
    const trimmed = line.trim();
    if (trimmed.length === 0) continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(trimmed);
    } catch {
      continue; // one truncated write must not hide the rest of the run
    }
    const rec = asRecord(parsed);
    if (rec === undefined || typeof rec.id !== "string" || !isStatus(rec.status)) continue;
    events.push({
      id: rec.id,
      runner: typeof rec.runner === "string" ? rec.runner : "",
      status: rec.status,
      elapsedMs: typeof rec.elapsedMs === "number" ? rec.elapsedMs : 0,
      ...(typeof rec.capability === "string" ? { capability: rec.capability } : {}),
      ...(typeof rec.bucket === "string" ? { bucket: rec.bucket } : {}),
      ...(typeof rec.reason === "string" ? { reason: rec.reason } : {}),
      ...(typeof rec.detail === "string" ? { detail: rec.detail } : {}),
      at: typeof rec.at === "string" ? rec.at : "",
    });
  }
  return events;
}
