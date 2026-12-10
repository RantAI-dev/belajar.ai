// Answer-quality runs as the QA pages show them: what changed since the last run, and what a
// person's review does to the count.
import type { components } from "../../contracts/api.gen";

export type EvalRun = components["schemas"]["EvalRunDto"];
export type EvalCase = components["schemas"]["EvalCaseDto"];
export type EvalKind = components["schemas"]["EvalKindDto"];
export type EvalReview = components["schemas"]["EvalReviewDto"];
export type ReviewVerdict = components["schemas"]["ReviewVerdictDto"];
export type EvalRunDetail = components["schemas"]["EvalRunDetailDto"];

export const KIND_LABEL: Readonly<Record<EvalKind, string>> = {
  smoke: "Smoke",
  golden: "Golden",
};

export const KIND_HINT: Readonly<Record<EvalKind, string>> = {
  smoke: "8 kasus, ±1 menit",
  golden: "Semua kasus, ±20 menit",
};

export const RUN_STATUS_LABEL: Readonly<Record<EvalRun["status"], string>> = {
  queued: "Mengantre",
  running: "Berjalan",
  done: "Selesai",
  failed: "Gagal jalan",
};

export const CASE_STATUS_LABEL: Readonly<Record<EvalCase["status"], string>> = {
  pass: "Lolos",
  fail: "Gagal",
  infra: "Gangguan",
};

export const VERDICT_LABEL: Readonly<Record<ReviewVerdict, string>> = {
  check_wrong: "Cek-nya yang salah",
  real_failure: "Memang salah",
};

/** Why a run could not finish, in words. */
export const runErrorText = (error: string | null | undefined): string | null => {
  if (error === null || error === undefined) return null;
  if (error === "worker_lost") return "Worker berhenti di tengah jalan.";
  if (error === "not_picked_up") return "Tidak ada worker yang mengambil run ini.";
  if (error === "runner_config_error") return "Konfigurasi runner salah (env file atau kunci).";
  if (error === "runner_spawn_failed") return "Runner tidak bisa dijalankan di mesin worker.";
  return `Runner berhenti (${error}).`;
};

export const isActive = (run: Pick<EvalRun, "status">): boolean =>
  run.status === "queued" || run.status === "running";

/** `regressed`: passed last run, not now. `fixed`: the other way. Nothing when unknown or same. */
export type CaseChange = "regressed" | "fixed";

export const changeOf = (c: Pick<EvalCase, "status" | "previousStatus">): CaseChange | null => {
  const before = c.previousStatus;
  if (before === null || before === undefined || before === c.status) return null;
  if (before === "pass") return "regressed";
  if (c.status === "pass") return "fixed";
  return null;
};

/** A failure a person marked as the check's mistake no longer counts against the answer. */
export const countsAsPass = (c: Pick<EvalCase, "status" | "review">): boolean =>
  c.status === "pass" || (c.status === "fail" && c.review?.verdict === "check_wrong");

export type CapabilityScore = {
  readonly capability: string;
  readonly passed: number;
  readonly total: number;
};

const ORDER = ["ask", "learn", "practice"];

/** Passed over total per capability, reviews applied, in the app's order. */
export const capabilityScores = (cases: readonly EvalCase[]): readonly CapabilityScore[] => {
  const by = new Map<string, { passed: number; total: number }>();
  for (const c of cases) {
    const s = by.get(c.capability) ?? { passed: 0, total: 0 };
    s.total += 1;
    if (countsAsPass(c)) s.passed += 1;
    by.set(c.capability, s);
  }
  return [...by.entries()]
    .map(([capability, s]) => ({ capability, ...s }))
    .sort((a, b) => rank(a.capability) - rank(b.capability));
};

const rank = (capability: string): number => {
  const i = ORDER.indexOf(capability);
  return i === -1 ? ORDER.length : i;
};

/** "1 mnt 4 dtk", "48 dtk"; `null` until the run has both ends. */
export const runDuration = (run: Pick<EvalRun, "startedAt" | "endedAt">): string | null => {
  if (!run.startedAt || !run.endedAt) return null;
  const ms = new Date(run.endedAt).getTime() - new Date(run.startedAt).getTime();
  if (!Number.isFinite(ms) || ms < 0) return null;
  const seconds = Math.round(ms / 1000);
  const minutes = Math.floor(seconds / 60);
  return minutes === 0 ? `${seconds} dtk` : `${minutes} mnt ${seconds % 60} dtk`;
};

export const seconds = (ms: number): string => `${(ms / 1000).toFixed(1)} dtk`;

export const shortCommit = (commit: string | null | undefined): string | null =>
  commit ? commit.slice(0, 7) : null;
