#!/usr/bin/env bun
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { checkAskResult, checkLearnTurns, checkPracticeResult, citedFigures } from "./checks";
import type {
  AskCase,
  Capability,
  CaseReport,
  ChatTurnResult,
  GoldenCase,
  LearnCase,
  PracticeCase,
  PracticeQuestion,
  UpstreamSource,
} from "./types";

const CHECK_PROMPT = "Beri aku 1 pertanyaan singkat untuk cek pemahamanku tentang bab ini.";
const QUIZ_PROMPT = "Buat 3 soal pilihan ganda singkat tentang bab ini.";

type CliOpts = {
  readonly dataset: string;
  readonly envFile?: string;
  readonly only?: Capability;
  readonly idPrefix?: string;
  readonly limit?: number;
  readonly delayMs: number;
  readonly outDir: string;
};

function parseArgs(argv: readonly string[]): CliOpts {
  let dataset = join(import.meta.dir, "golden-v1.jsonl");
  let envFile: string | undefined;
  let only: Capability | undefined;
  let idPrefix: string | undefined;
  let limit: number | undefined;
  let delayMs = 1000;
  let outDir = `/tmp/belajar-eval-${new Date().toISOString().replace(/[:.]/g, "-")}`;

  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    const next = argv[i + 1];
    if (a === "--dataset" && next !== undefined) {
      dataset = next;
      i += 1;
    } else if (a === "--env-file" && next !== undefined) {
      envFile = next;
      i += 1;
    } else if (a === "--only" && (next === "ask" || next === "learn" || next === "practice")) {
      only = next;
      i += 1;
    } else if (a === "--id" && next !== undefined) {
      idPrefix = next;
      i += 1;
    } else if (a === "--limit" && next !== undefined) {
      limit = Number(next);
      i += 1;
    } else if (a === "--delay-ms" && next !== undefined) {
      delayMs = Number(next);
      i += 1;
    } else if (a === "--out" && next !== undefined) {
      outDir = next;
      i += 1;
    }
  }
  return {
    dataset,
    ...(envFile === undefined ? {} : { envFile }),
    ...(only === undefined ? {} : { only }),
    ...(idPrefix === undefined ? {} : { idPrefix }),
    ...(limit === undefined || Number.isNaN(limit) ? {} : { limit }),
    delayMs: Number.isNaN(delayMs) ? 1000 : delayMs,
    outDir,
  };
}

function loadEnvMap(envFile?: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [k, v] of Object.entries(process.env)) {
    if (v !== undefined) out[k] = v;
  }
  if (envFile !== undefined) {
    const raw = readFileSync(envFile, "utf8");
    for (const line of raw.split("\n")) {
      const trimmed = line.trim();
      if (trimmed.length === 0 || trimmed.startsWith("#")) continue;
      const eq = trimmed.indexOf("=");
      if (eq <= 0) continue;
      const key = trimmed.slice(0, eq).trim();
      const val = trimmed
        .slice(eq + 1)
        .trim()
        .replace(/^"(.*)"$/, "$1");
      if (out[key] === undefined) out[key] = val;
    }
  }
  return out;
}

function parseClientKeys(raw: string): Map<string, string> {
  const map = new Map<string, string>();
  for (const entry of raw.split(",")) {
    const trimmed = entry.trim();
    const eq = trimmed.indexOf("=");
    if (eq <= 0) continue;
    map.set(trimmed.slice(0, eq).trim(), trimmed.slice(eq + 1).trim());
  }
  return map;
}

function keyFor(keys: Map<string, string>, grade: number, assistant: Capability): string {
  const k = keys.get(`${grade}.${assistant}`);
  if (k === undefined || k.length === 0) {
    throw new Error(`Missing upstream key for ${grade}.${assistant}`);
  }
  return k;
}

async function callChat(
  baseUrl: string,
  bearer: string,
  messages: ReadonlyArray<{ readonly role: string; readonly content: string }>,
  mapel?: string,
): Promise<ChatTurnResult> {
  const started = performance.now();
  const body = mapel === undefined ? { messages } : { messages, mapel };
  const resp = await fetch(`${baseUrl}/api/v1/chat/completions`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${bearer}`,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
  });
  if (!resp.ok) {
    return {
      text: "",
      sources: [],
      grounded: false,
      retrievalScore: null,
      elapsedMs: Math.round(performance.now() - started),
      error: `HTTP ${resp.status}`,
    };
  }
  const raw = await resp.text();
  let text = "";
  let sources: UpstreamSource[] = [];
  let grounded = false;
  let retrievalScore: number | null = null;
  let error: string | undefined;
  let currentEvent = "message";

  for (const line of raw.split("\n")) {
    if (line.startsWith("event:")) {
      currentEvent = line.slice(6).trim();
      continue;
    }
    if (!line.startsWith("data:")) continue;
    const payload = line.slice(5).trim();
    if (payload === "[DONE]") break;
    try {
      const obj = JSON.parse(payload) as Record<string, unknown>;
      if (currentEvent === "error") {
        const errObj = obj.error as Record<string, unknown> | undefined;
        error = typeof errObj?.message === "string" ? errObj.message : payload;
      } else {
        const choices = obj.choices as Array<{ delta?: { content?: string } }> | undefined;
        const piece = choices?.[0]?.delta?.content;
        if (typeof piece === "string") text += piece;
        if (Array.isArray(obj.sources)) sources = obj.sources as UpstreamSource[];
        if (typeof obj.grounded === "boolean") grounded = obj.grounded;
        if (typeof obj.retrieval_score === "number") retrievalScore = obj.retrieval_score;
      }
    } catch {
      // ignore non-JSON SSE keepalives
    }
    currentEvent = "message";
  }
  return {
    text,
    sources,
    grounded,
    retrievalScore,
    elapsedMs: Math.round(performance.now() - started),
    ...(error === undefined ? {} : { error }),
  };
}

async function probeFigureUrl(
  url: string,
): Promise<{ readonly url: string; readonly ok: boolean; readonly detail: string }> {
  try {
    const r = await fetch(url);
    const ct = r.headers.get("content-type") ?? "";
    const buf = await r.arrayBuffer();
    const good = r.ok && ct.startsWith("image/") && buf.byteLength > 500;
    return {
      url,
      ok: good,
      detail: `HTTP ${r.status} ${ct} (${buf.byteLength} B)`,
    };
  } catch (e) {
    return { url, ok: false, detail: String(e) };
  }
}

function buildAskProfile(grade: number, mapel?: string): string {
  const m = mapel === undefined ? "semua mapel" : mapel;
  return `Kamu adalah guru pendamping untuk Rani, siswa kelas ${grade}. Mapel: ${m}. Jawab hanya berdasarkan buku pelajaran, dengan bahasa sederhana yang sesuai untuk siswa kelas ${grade}.`;
}

function buildLearnProfile(grade: number, mapel: string, chapterTitle: string): string {
  return `Kamu adalah guru pendamping untuk Rani, siswa kelas ${grade}. Mapel: ${mapel}. Bab: ${chapterTitle}. Jawab hanya berdasarkan buku pelajaran, dengan bahasa sederhana yang sesuai untuk siswa kelas ${grade}.`;
}

async function runAsk(baseUrl: string, keys: Map<string, string>, c: AskCase): Promise<CaseReport> {
  const bearer = keyFor(keys, c.grade, "ask");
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
  };
  for (const turn of c.turns) {
    messages.push({ role: "user", content: turn });
    last = await callChat(baseUrl, bearer, messages, c.mapel);
    totalMs += last.elapsedMs;
    messages.push({ role: "assistant", content: last.text });
    if (last.error !== undefined) break;
  }
  const figs = citedFigures(last.sources).slice(0, 2);
  const probes = [];
  for (const f of figs) {
    if (f.figure_url) probes.push(await probeFigureUrl(f.figure_url));
  }
  const checks = checkAskResult(c, last, probes);
  return {
    id: c.id,
    capability: c.capability,
    category: c.category,
    grade: c.grade,
    passed: checks.every((x) => x.passed),
    elapsedMs: totalMs,
    checks,
    preview: last.text.replace(/\s+/g, " ").slice(0, 140),
  };
}

async function runLearn(
  baseUrl: string,
  keys: Map<string, string>,
  c: LearnCase,
): Promise<CaseReport> {
  const bearer = keyFor(keys, c.grade, "learn");
  const messages: Array<{ role: string; content: string }> = [
    { role: "system", content: buildLearnProfile(c.grade, c.mapel, c.chapterTitle) },
  ];
  let totalMs = 0;

  const send = async (content: string): Promise<ChatTurnResult> => {
    messages.push({ role: "user", content });
    const res = await callChat(baseUrl, bearer, messages, c.mapel);
    totalMs += res.elapsedMs;
    messages.push({ role: "assistant", content: res.text });
    return res;
  };

  const explain = await send(
    `Jelaskan bab ${c.chapterTitle} untuk kelas ${c.grade} dengan sederhana.`,
  );
  const check = await send(CHECK_PROMPT);
  let feedback: ChatTurnResult | undefined;
  if (c.feedbackBranch !== undefined) {
    feedback = await send(c.feedbackBranch.studentReply);
  }
  const quiz = await send(QUIZ_PROMPT);

  const checks = checkLearnTurns(c, {
    explain,
    check,
    ...(feedback === undefined ? {} : { feedback }),
    quiz,
  });
  return {
    id: c.id,
    capability: c.capability,
    category: c.category,
    grade: c.grade,
    passed: checks.every((x) => x.passed),
    elapsedMs: totalMs,
    checks,
    preview: `explain(${explain.text.length}c) -> check(${check.text.length}c) -> quiz(${quiz.text.length}c)`,
  };
}

async function runPractice(
  baseUrl: string,
  keys: Map<string, string>,
  c: PracticeCase,
): Promise<CaseReport> {
  const bearer = keyFor(keys, c.grade, "practice");
  const started = performance.now();
  const resp = await fetch(`${baseUrl}/api/v1/practice/generate`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${bearer}`,
      "content-type": "application/json",
    },
    body: JSON.stringify({
      topic: c.topic,
      mapel: c.mapel,
      practice_type: c.practiceType,
      total_questions: c.totalQuestions,
    }),
  });

  let streamError: string | undefined;
  let questions: PracticeQuestion[] = [];
  if (!resp.ok) {
    streamError = `HTTP ${resp.status}`;
  } else {
    const raw = await resp.text();
    let currentEvent = "message";
    for (const line of raw.split("\n")) {
      if (line.startsWith("event:")) {
        currentEvent = line.slice(6).trim();
        continue;
      }
      if (!line.startsWith("data:")) continue;
      const payload = line.slice(5).trim();
      try {
        const obj = JSON.parse(payload) as Record<string, unknown>;
        if (currentEvent === "error") {
          const errObj = obj.error as Record<string, unknown> | undefined;
          streamError = typeof errObj?.message === "string" ? errObj.message : payload;
        } else if (currentEvent === "result" && Array.isArray(obj.questions)) {
          questions = obj.questions as PracticeQuestion[];
        }
      } catch {
        // ignore keepalives
      }
      currentEvent = "message";
    }
  }

  let gradeCheck: { readonly passed: boolean; readonly detail: string } | undefined;
  if (c.verifyGrading && questions.length > 0 && streamError === undefined) {
    const allRight = questions.map((q) => ({ question_id: q.id, selected: q.answer }));
    const allWrong = questions.map((q) => ({
      question_id: q.id,
      selected: ["A", "B", "C", "D"].filter((l) => !q.answer.includes(l)).slice(0, 1),
    }));
    const gradeReq = async (
      answers: ReadonlyArray<{ question_id: string; selected: readonly string[] }>,
    ) =>
      fetch(`${baseUrl}/api/v1/practice/grade`, {
        method: "POST",
        headers: {
          Authorization: `Bearer ${bearer}`,
          "content-type": "application/json",
        },
        body: JSON.stringify({ practice: { questions }, answers }),
      });

    const [rRight, rWrong] = await Promise.all([gradeReq(allRight), gradeReq(allWrong)]);
    if (!rRight.ok || !rWrong.ok) {
      gradeCheck = { passed: false, detail: `grade HTTP ${rRight.status}/${rWrong.status}` };
    } else {
      const gRight = (await rRight.json()) as {
        score?: number;
        results?: Array<{ correct?: boolean }>;
      };
      const gWrong = (await rWrong.json()) as {
        score?: number;
        results?: Array<{ correct?: boolean }>;
      };
      const exact =
        gRight.score === questions.length &&
        (gRight.results ?? []).every((r) => r.correct === true) &&
        gWrong.score === 0 &&
        (gWrong.results ?? []).every((r) => r.correct === false);
      gradeCheck = {
        passed: exact,
        detail: `allRight=${gRight.score ?? "?"}/${questions.length}, allWrong=${gWrong.score ?? "?"}/${questions.length}`,
      };
    }
  }

  const elapsedMs = Math.round(performance.now() - started);
  const checks = checkPracticeResult(c, questions, streamError, gradeCheck);
  return {
    id: c.id,
    capability: c.capability,
    category: c.category,
    grade: c.grade,
    passed: checks.every((x) => x.passed),
    elapsedMs,
    checks,
    preview:
      streamError !== undefined
        ? `error: ${streamError}`
        : `${questions.length}q: ${questions[0]?.question.slice(0, 95) ?? "-"}`,
  };
}

function percentile(values: readonly number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length));
  return sorted[idx] ?? 0;
}

function renderMarkdown(reports: readonly CaseReport[]): string {
  const total = reports.length;
  const passed = reports.filter((r) => r.passed).length;
  const times = reports.map((r) => r.elapsedMs);
  const lines: string[] = [
    "# belajar.ai AI Eval Scorecard",
    "",
    `- **Overall:** ${passed}/${total} (${total === 0 ? 0 : Math.round((passed / total) * 100)}%)`,
    `- **Latency:** p50 = ${(percentile(times, 50) / 1000).toFixed(1)}s, p95 = ${(percentile(times, 95) / 1000).toFixed(1)}s`,
    "",
    "## By Capability",
    "",
    "| Capability | Passed | Rate | Median Time |",
    "|---|---:|---:|---:|",
  ];
  for (const cap of ["ask", "learn", "practice"] as const) {
    const sub = reports.filter((r) => r.capability === cap);
    if (sub.length === 0) continue;
    const okN = sub.filter((r) => r.passed).length;
    const p50 = (
      percentile(
        sub.map((r) => r.elapsedMs),
        50,
      ) / 1000
    ).toFixed(1);
    lines.push(
      `| ${cap} | ${okN}/${sub.length} | ${Math.round((okN / sub.length) * 100)}% | ${p50}s |`,
    );
  }
  lines.push(
    "",
    "## Case Results",
    "",
    "| ID | Cap | Cat | Gr | Status | Time | Failed Checks |",
    "|---|---|---|---:|---|---:|---|",
  );
  for (const r of reports) {
    const failed = r.checks
      .filter((x) => !x.passed)
      .map((x) => `${x.name}: ${x.detail}`)
      .join("; ");
    lines.push(
      `| ${r.id} | ${r.capability} | ${r.category} | ${r.grade} | ${r.passed ? "PASS" : "FAIL"} | ${(r.elapsedMs / 1000).toFixed(1)}s | ${failed || "-"} |`,
    );
  }
  return `${lines.join("\n")}\n`;
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const env = loadEnvMap(opts.envFile);
  const baseUrl = (
    env.EVAL_UPSTREAM_URL ??
    env.PILOT_PUBLIC_URL ??
    "http://127.0.0.1:18095"
  ).replace(/\/$/, "");
  const rawKeys = env.EVAL_CLIENT_KEYS ?? env.PILOT_CLIENT_KEYS ?? "";
  const keys = parseClientKeys(rawKeys);
  if (keys.size === 0) {
    console.error("Set PILOT_CLIENT_KEYS / EVAL_CLIENT_KEYS or pass --env-file <path>.");
    process.exit(1);
  }

  let cases: GoldenCase[] = readFileSync(opts.dataset, "utf8")
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0 && !l.startsWith("#"))
    .map((l) => JSON.parse(l) as GoldenCase);

  if (opts.only !== undefined) cases = cases.filter((c) => c.capability === opts.only);
  if (opts.idPrefix !== undefined) {
    const prefix = opts.idPrefix;
    cases = cases.filter((c) => c.id.startsWith(prefix));
  }
  if (opts.limit !== undefined && opts.limit > 0) cases = cases.slice(0, opts.limit);

  console.log(`Running ${cases.length} golden case(s) serially against ${baseUrl}...\n`);
  const reports: CaseReport[] = [];
  for (let i = 0; i < cases.length; i += 1) {
    const c = cases[i];
    if (c === undefined) continue;
    const report =
      c.capability === "ask"
        ? await runAsk(baseUrl, keys, c)
        : c.capability === "learn"
          ? await runLearn(baseUrl, keys, c)
          : await runPractice(baseUrl, keys, c);
    reports.push(report);
    const failed = report.checks
      .filter((x) => !x.passed)
      .map((x) => `${x.name}(${x.detail})`)
      .join(", ");
    console.log(
      `[${i + 1}/${cases.length}] ${report.passed ? "PASS" : "FAIL"} ${report.id} (${(report.elapsedMs / 1000).toFixed(1)}s)${failed ? ` -> ${failed}` : ""}`,
    );
    if (i + 1 < cases.length && opts.delayMs > 0) {
      await Bun.sleep(opts.delayMs);
    }
  }

  mkdirSync(opts.outDir, { recursive: true });
  const md = renderMarkdown(reports);
  writeFileSync(join(opts.outDir, "report.json"), JSON.stringify(reports, null, 2));
  writeFileSync(join(opts.outDir, "report.md"), md);
  console.log(`\n${md}`);
  console.log(`Saved reports to ${opts.outDir}`);
}

await main();
