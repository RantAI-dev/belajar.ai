#!/usr/bin/env bun
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { checkAskResult, checkLearnTurns, checkPracticeResult, citedFigures } from "./checks";
import { parseRunnerArgs, type RunnerOptions } from "./cli";
import { engineHostOf, keyFor, loadEnvMap, missingKeys, parseClientKeys, resolveBaseUrl } from "./env";
import { runExitCode } from "./exit-code";
import { type FetchOptions, probeImage } from "./http";
import { formatFailure, isInfraFailure, isPracticeRefusal } from "./failures";
import { evaluateGrading } from "./practice-wire";
import { generatePractice, gradePractice } from "./practice-client";
import {
  appendRunEvent,
  createRunDir,
  defaultRunDir,
  gitCommit,
  makeManifest,
  writeManifest,
  writeReportFiles,
} from "./run-store";
import { renderMarkdown, statusLabel } from "./scorecard";
import { SMOKE_DEADLINE_MS, SMOKE_IDS } from "./smoke";
import { callChat } from "./sse";
import type {
  AskCase,
  CaseReport,
  CaseStatus,
  ChatTurnResult,
  CheckOutcome,
  GoldenCase,
  LearnCase,
  PracticeCase,
  PracticeQuestion,
  RunEvent,
  StreamFailure,
} from "./types";

const CHECK_PROMPT = "Beri aku 1 pertanyaan singkat untuk cek pemahamanku tentang bab ini.";
const QUIZ_PROMPT = "Buat 3 soal pilihan ganda singkat tentang bab ini.";

type Context = {
  readonly baseUrl: string;
  readonly keys: Map<string, string>;
  readonly fetch: FetchOptions;
};

function statusFor(
  failures: ReadonlyArray<StreamFailure | undefined>,
  checks: readonly CheckOutcome[],
): CaseStatus {
  if (failures.some((failure) => isInfraFailure(failure))) return "infra";
  if (failures.some((failure) => failure !== undefined)) return "fail";
  return checks.every((check) => check.passed) ? "pass" : "fail";
}

function reasonFor(
  status: CaseStatus,
  failures: ReadonlyArray<StreamFailure | undefined>,
  checks: readonly CheckOutcome[],
): string | undefined {
  if (status === "pass") return undefined;
  const infra = failures.find((failure) => isInfraFailure(failure));
  if (infra !== undefined) return formatFailure(infra);
  const failed = checks.filter((check) => !check.passed).map((check) => check.name);
  if (failed.length > 0) return failed.join(",");
  const other = failures.find((failure) => failure !== undefined);
  return other === undefined ? undefined : formatFailure(other);
}

function buildReport(input: {
  readonly id: string;
  readonly capability: CaseReport["capability"];
  readonly category: string;
  readonly grade: number;
  readonly status: CaseStatus;
  readonly elapsedMs: number;
  readonly checks: readonly CheckOutcome[];
  readonly preview: string;
  readonly failures: ReadonlyArray<StreamFailure | undefined>;
}): CaseReport {
  const reason = reasonFor(input.status, input.failures, input.checks);
  return {
    id: input.id,
    capability: input.capability,
    category: input.category,
    grade: input.grade,
    passed: input.status === "pass",
    status: input.status,
    elapsedMs: input.elapsedMs,
    checks: input.checks,
    preview: input.preview,
    ...(reason === undefined ? {} : { reason }),
  };
}

function buildAskProfile(grade: number, mapel?: string): string {
  const m = mapel === undefined ? "semua mapel" : mapel;
  return `Kamu adalah guru pendamping untuk Rani, siswa kelas ${grade}. Mapel: ${m}. Jawab hanya berdasarkan buku pelajaran, dengan bahasa sederhana yang sesuai untuk siswa kelas ${grade}.`;
}

function buildLearnProfile(grade: number, mapel: string, chapterTitle: string): string {
  return `Kamu adalah guru pendamping untuk Rani, siswa kelas ${grade}. Mapel: ${mapel}. Bab: ${chapterTitle}. Jawab hanya berdasarkan buku pelajaran, dengan bahasa sederhana yang sesuai untuk siswa kelas ${grade}.`;
}

async function runAsk(ctx: Context, c: AskCase): Promise<CaseReport> {
  const bearer = keyFor(ctx.keys, c.grade, "ask") ?? "";
  const messages: Array<{ role: string; content: string }> = [
    { role: "system", content: buildAskProfile(c.grade, c.mapel) },
  ];
  let totalMs = 0;
  let last: ChatTurnResult = {
    text: "",
    sources: [],
    grounded: false,
    retrievalScore: null,
    elapsedMs: 0,
    completed: false,
  };
  for (const turn of c.turns) {
    messages.push({ role: "user", content: turn });
    last = await callChat(ctx.baseUrl, bearer, messages, c.mapel, ctx.fetch);
    totalMs += last.elapsedMs;
    messages.push({ role: "assistant", content: last.text });
    if (last.error !== undefined) break;
  }
  const figs = citedFigures(last.sources).slice(0, 2);
  const probes: Array<{ readonly url: string; readonly ok: boolean; readonly detail: string }> = [];
  for (const figure of figs) {
    if (!figure.figure_url) continue;
    const probe = await probeImage(figure.figure_url, ctx.fetch);
    probes.push({ url: figure.figure_url, ok: probe.ok, detail: probe.detail });
  }
  const checks = checkAskResult(c, last, probes);
  const status = statusFor([last.error], checks);
  return buildReport({
    id: c.id,
    capability: c.capability,
    category: c.category,
    grade: c.grade,
    status,
    elapsedMs: totalMs,
    checks,
    preview: last.text.replace(/\s+/g, " ").slice(0, 140),
    failures: [last.error],
  });
}

async function runLearn(ctx: Context, c: LearnCase): Promise<CaseReport> {
  const bearer = keyFor(ctx.keys, c.grade, "learn") ?? "";
  const messages: Array<{ role: string; content: string }> = [
    { role: "system", content: buildLearnProfile(c.grade, c.mapel, c.chapterTitle) },
  ];
  let totalMs = 0;

  const send = async (content: string): Promise<ChatTurnResult> => {
    messages.push({ role: "user", content });
    const result = await callChat(ctx.baseUrl, bearer, messages, c.mapel, ctx.fetch);
    totalMs += result.elapsedMs;
    messages.push({ role: "assistant", content: result.text });
    return result;
  };

  const explain = await send(
    `Jelaskan bab ${c.chapterTitle} untuk kelas ${c.grade} dengan sederhana.`,
  );
  // Once a turn breaks, stop calling the engine: four times the same outage costs four timeouts.
  const check = explain.error !== undefined ? explain : await send(CHECK_PROMPT);
  let feedback: ChatTurnResult | undefined;
  if (c.feedbackBranch !== undefined) {
    feedback = check.error !== undefined ? check : await send(c.feedbackBranch.studentReply);
  }
  const quiz =
    check.error !== undefined || (feedback !== undefined && feedback.error !== undefined)
      ? check
      : await send(QUIZ_PROMPT);

  const checks = checkLearnTurns(c, {
    explain,
    check,
    ...(feedback === undefined ? {} : { feedback }),
    quiz,
  });
  const failures = [explain.error, check.error, feedback?.error, quiz.error];
  const status = statusFor(failures, checks);
  return buildReport({
    id: c.id,
    capability: c.capability,
    category: c.category,
    grade: c.grade,
    status,
    elapsedMs: totalMs,
    checks,
    preview: `explain(${explain.text.length}c) -> check(${check.text.length}c) -> quiz(${quiz.text.length}c)`,
    failures,
  });
}

function wrongSelection(question: PracticeQuestion): string[] {
  const wrong = ["A", "B", "C", "D"].filter((label) => !question.answer.includes(label));
  return wrong.slice(0, 1);
}

async function runPractice(ctx: Context, c: PracticeCase): Promise<CaseReport> {
  const bearer = keyFor(ctx.keys, c.grade, "practice") ?? "";
  const started = performance.now();
  const generated = await generatePractice(
    ctx.baseUrl,
    bearer,
    {
      topic: c.topic,
      mapel: c.mapel,
      practice_type: c.practiceType,
      total_questions: c.totalQuestions,
    },
    ctx.fetch,
  );
  const questions = generated.questions;

  let gradeCheck: { readonly passed: boolean; readonly detail: string } | undefined;
  let gradeFailure: StreamFailure | undefined;
  if (c.verifyGrading && questions.length > 0 && generated.failure === undefined) {
    const allRight = questions.map((q) => ({ question_id: q.id, selected: q.answer }));
    const allWrong = questions.map((q) => ({
      question_id: q.id,
      selected: wrongSelection(q),
    }));
    const partial = questions.map((q, index) => ({
      question_id: q.id,
      selected: index === 0 ? q.answer : wrongSelection(q),
    }));
    const [right, wrong, one] = await Promise.all([
      gradePractice(ctx.baseUrl, bearer, questions, allRight, ctx.fetch),
      gradePractice(ctx.baseUrl, bearer, questions, allWrong, ctx.fetch),
      gradePractice(ctx.baseUrl, bearer, questions, partial, ctx.fetch),
    ]);
    const firstFailure = !right.ok
      ? right.failure
      : !wrong.ok
        ? wrong.failure
        : !one.ok
          ? one.failure
          : undefined;
    if (firstFailure !== undefined) {
      gradeFailure = firstFailure;
      gradeCheck = { passed: false, detail: formatFailure(firstFailure) };
    } else if (right.ok && wrong.ok && one.ok) {
      gradeCheck = evaluateGrading({
        total: questions.length,
        allRight: right.response,
        allWrong: wrong.response,
        partial: one.response,
      });
    }
  }

  const elapsedMs = Math.round(performance.now() - started);
  const checks = checkPracticeResult(
    c,
    questions,
    generated.failure,
    gradeCheck,
  );
  const failures = [generated.failure, gradeFailure];
  let status: CaseStatus;
  if (c.expectError) {
    if (generated.failure !== undefined && isPracticeRefusal(generated.failure)) {
      status = "pass";
    } else if (isInfraFailure(generated.failure)) {
      status = "infra";
    } else {
      status = "fail";
    }
  } else {
    status = statusFor(failures, checks);
  }
  return buildReport({
    id: c.id,
    capability: c.capability,
    category: c.category,
    grade: c.grade,
    status,
    elapsedMs,
    checks,
    preview:
      generated.failure !== undefined
        ? `error: ${formatFailure(generated.failure)}`
        : `${questions.length}q: ${questions[0]?.question.slice(0, 95) ?? "-"}`,
    failures,
  });
}

function readGolden(path: string): GoldenCase[] {
  const raw = readFileSync(path, "utf8");
  const cases: GoldenCase[] = [];
  for (const line of raw.split("\n")) {
    const trimmed = line.trim();
    if (trimmed.length === 0 || trimmed.startsWith("#")) continue;
    cases.push(JSON.parse(trimmed) as GoldenCase);
  }
  return cases;
}

function selectCases(all: GoldenCase[], opts: RunnerOptions): GoldenCase[] | string {
  if (opts.smoke) {
    const byId = new Map(all.map((c) => [c.id, c]));
    const missing = SMOKE_IDS.filter((id) => !byId.has(id));
    if (missing.length > 0) return `SMOKE_IDS not in ${opts.dataset}: ${missing.join(", ")}`;
    const selected: GoldenCase[] = [];
    for (const id of SMOKE_IDS) {
      const found = byId.get(id);
      if (found !== undefined) selected.push(found);
    }
    return selected;
  }
  let cases = all;
  if (opts.only !== undefined) cases = cases.filter((c) => c.capability === opts.only);
  if (opts.idPrefix !== undefined) {
    const prefix = opts.idPrefix;
    cases = cases.filter((c) => c.id.startsWith(prefix));
  }
  if (opts.limit !== undefined) cases = cases.slice(0, opts.limit);
  return cases;
}

function eventFor(runner: string, report: CaseReport): RunEvent {
  return {
    id: report.id,
    runner,
    status: report.status,
    elapsedMs: report.elapsedMs,
    capability: report.capability,
    ...(report.reason === undefined ? {} : { reason: report.reason }),
    detail: report.preview,
    at: new Date().toISOString(),
  };
}

function skippedReport(c: GoldenCase, reason: string): CaseReport {
  return {
    id: c.id,
    capability: c.capability,
    category: c.category,
    grade: c.grade,
    passed: false,
    status: "infra",
    elapsedMs: 0,
    checks: [],
    preview: `not run: ${reason}`,
    reason,
  };
}

function configError(message: string): number {
  console.error(message);
  return 2;
}

async function main(): Promise<number> {
  const argv = process.argv.slice(2);
  const parsed = parseRunnerArgs(argv, {
    dataset: join(import.meta.dir, "golden-v1.jsonl"),
    delayMs: 1000,
    timeoutMs: 120000,
  });
  if (!parsed.ok) return configError(parsed.error);
  const opts = parsed.value;

  let env: Record<string, string>;
  try {
    env = loadEnvMap(opts.envFile);
  } catch (error) {
    return configError(`Cannot read env file: ${error instanceof Error ? error.message : error}`);
  }
  const baseUrl = resolveBaseUrl(env);
  if (baseUrl === undefined) return configError("EVAL_UPSTREAM_URL / PILOT_PUBLIC_URL is not a URL");

  let all: GoldenCase[];
  try {
    all = readGolden(opts.dataset);
  } catch (error) {
    return configError(`Cannot read dataset ${opts.dataset}: ${error instanceof Error ? error.message : error}`);
  }
  const selected = selectCases(all, opts);
  if (typeof selected === "string") return configError(selected);
  const cases = selected;
  if (cases.length === 0) return configError("No case matched the filters.");

  const keys = parseClientKeys(env.EVAL_CLIENT_KEYS ?? env.PILOT_CLIENT_KEYS ?? "");
  const missing = missingKeys(
    cases.map((c) => ({ grade: c.grade, capability: c.capability })),
    keys,
  );
  if (keys.size === 0) {
    return configError("Set PILOT_CLIENT_KEYS / EVAL_CLIENT_KEYS or pass --env-file <path>.");
  }
  if (missing.length > 0) {
    return configError(`Missing upstream key(s): ${missing.join(", ")}`);
  }

  const runner = opts.smoke ? "smoke" : "golden";
  const outDir = opts.outDir ?? defaultRunDir(join(import.meta.dir, "runs"), runner, new Date());
  createRunDir(outDir);
  const startedAt = new Date().toISOString();
  const startedMs = Date.now();
  const deadline = opts.smoke ? startedMs + SMOKE_DEADLINE_MS : undefined;
  const ctx: Context = {
    baseUrl,
    keys,
    fetch: {
      timeoutMs: opts.timeoutMs,
      ...(deadline === undefined ? {} : { deadline }),
    },
  };

  console.log(
    `Running ${cases.length} golden case(s) serially against ${baseUrl}${opts.smoke ? " (smoke)" : ""}...\n`,
  );
  const reports: CaseReport[] = [];
  const events: RunEvent[] = [];
  const delayMs = opts.smoke ? 0 : opts.delayMs;
  let timedOut = false;

  const record = (report: CaseReport): void => {
    reports.push(report);
    const event = eventFor(runner, report);
    events.push(event);
    appendRunEvent(outDir, event);
  };

  for (let i = 0; i < cases.length; i += 1) {
    const c = cases[i];
    if (c === undefined) continue;
    if (deadline !== undefined && Date.now() >= deadline) {
      timedOut = true;
      for (const skipped of cases.slice(i)) {
        record(skippedReport(skipped, "smoke deadline exceeded"));
      }
      break;
    }

    let report: CaseReport;
    try {
      report =
        c.capability === "ask"
          ? await runAsk(ctx, c)
          : c.capability === "learn"
            ? await runLearn(ctx, c)
            : await runPractice(ctx, c);
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error);
      report = {
        id: c.id,
        capability: c.capability,
        category: c.category,
        grade: c.grade,
        passed: false,
        status: "fail",
        elapsedMs: 0,
        checks: [{ name: "internal_error", passed: false, detail }],
        preview: `internal error: ${detail}`,
        reason: "internal_error",
      };
    }
    record(report);
    const failed = report.checks
      .filter((check) => !check.passed)
      .map((check) => `${check.name}(${check.detail})`)
      .join(", ");
    console.log(
      `[${i + 1}/${cases.length}] ${statusLabel(report.status)} ${report.id} (${(report.elapsedMs / 1000).toFixed(1)}s)${failed ? ` -> ${failed}` : ""}`,
    );
    if (deadline !== undefined && Date.now() >= deadline) {
      timedOut = true;
      for (const skipped of cases.slice(i + 1)) {
        record(skippedReport(skipped, "smoke deadline exceeded"));
      }
      break;
    }
    if (i + 1 < cases.length && delayMs > 0) {
      await Bun.sleep(delayMs);
    }
  }

  const endedAt = new Date().toISOString();
  const manifest = makeManifest({
    runner,
    // A deployed copy of the harness is no git checkout: the worker passes the deployed commit.
    gitCommit: process.env.EVAL_GIT_COMMIT || gitCommit(join(import.meta.dir, "..")),
    startedAt,
    endedAt,
    args: argv,
    engineHost: engineHostOf(baseUrl),
    events,
    ...(deadline === undefined ? {} : { deadlineMs: SMOKE_DEADLINE_MS }),
    ...(timedOut ? { timedOut } : {}),
  });
  writeManifest(outDir, manifest);
  const md = renderMarkdown(reports);
  writeReportFiles(outDir, reports, md);
  console.log(`\n${md}`);
  console.log(`Saved run to ${outDir}`);

  const statuses = reports.map((report) => report.status);
  if (timedOut) {
    console.error(`Smoke deadline of ${SMOKE_DEADLINE_MS / 1000}s exceeded.`);
    return 1;
  }
  return runExitCode(statuses);
}

if (import.meta.main) {
  process.exit(await main());
}
