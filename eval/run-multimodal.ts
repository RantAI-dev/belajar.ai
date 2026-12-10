#!/usr/bin/env bun
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { parseMultimodalArgs, type MultimodalOptions } from "./cli";
import { engineHostOf, keyFor, loadEnvMap, missingKeys, parseClientKeys, resolveBaseUrl } from "./env";
import { runExitCode } from "./exit-code";
import { formatFailure, isInfraFailure } from "./failures";
import { type FetchOptions, probeImage } from "./http";
import {
  appendRunEvent,
  createRunDir,
  defaultRunDir,
  gitCommit,
  makeManifest,
  writeManifest,
  writeReportFiles,
} from "./run-store";
import { callChat } from "./sse";
import type { CaseStatus, ChatTurnResult, RunEvent, StreamFailure, UpstreamSource } from "./types";

type Bucket =
  | "explicit_visual"
  | "proactive_visual"
  | "hard_visual_description"
  | "fine_grained_disambig"
  | "multiturn_visual"
  | "negative_ood_picture"
  | "negative_abstract_text"
  | "negative_qr_trap";

type MultimodalCase = {
  readonly id: string;
  readonly bucket: Bucket;
  readonly grade: number;
  readonly mapel?: string;
  readonly turns: readonly string[];
  readonly expectGrounded: boolean;
  readonly expectFigure: "required" | "preferred" | "optional" | "forbidden";
  readonly targetCaptionAny?: readonly string[];
  readonly forbidCaptionAny?: readonly string[];
  readonly targetDocContains?: string;
  readonly goldNote: string;
};

type FailureMode =
  | "PASS"
  | "UPSTREAM_ERROR"
  | "INFRA"
  | "GROUNDING_MISMATCH"
  | "NO_FIGURE_RETURNED"
  | "FIGURE_IN_CANDIDATES_NOT_CITED"
  | "WRONG_FIGURE_SHOWN"
  | "FORBIDDEN_FIGURE_SHOWN"
  | "FALSE_POSITIVE_FIGURE"
  | "FIGURE_HTTP_ERROR"
  | "CANT_SHOW_DISCLAIMER";

type CaseOutcome = {
  readonly id: string;
  readonly bucket: Bucket;
  readonly grade: number;
  readonly mapel: string;
  readonly passed: boolean;
  readonly status: CaseStatus;
  readonly figureShown: boolean;
  readonly figureMatchedTarget: boolean;
  readonly figureInAllSources: boolean;
  readonly failureMode: FailureMode;
  readonly grounded: boolean;
  readonly score: number | null;
  readonly elapsedMs: number;
  readonly shownCaption: string;
  readonly shownBook: string;
  readonly detail: string;
};

type Context = {
  readonly baseUrl: string;
  readonly keys: Map<string, string>;
  readonly fetch: FetchOptions;
};

const CANT_SHOW_RE =
  /(tidak|nggak|gak|belum)\s+bisa\s+(menampilkan|memperlihatkan|menunjukkan|mengirim)\s+gambar/i;

function matchesForbidden(c: MultimodalCase, source: UpstreamSource): boolean {
  if (c.forbidCaptionAny === undefined || c.forbidCaptionAny.length === 0) return false;
  const caption = `${source.figure_caption ?? ""} ${source.section ?? ""}`.toLowerCase();
  return c.forbidCaptionAny.some((keyword) => caption.includes(keyword.toLowerCase()));
}

function matchesTarget(c: MultimodalCase, source: UpstreamSource): boolean {
  if (matchesForbidden(c, source)) return false;
  const caption = `${source.figure_caption ?? ""} ${source.section ?? ""} ${source.title}`.toLowerCase();
  const docOk =
    c.targetDocContains === undefined ||
    source.title.toLowerCase().includes(c.targetDocContains.toLowerCase());
  const captionOk =
    c.targetCaptionAny === undefined ||
    c.targetCaptionAny.length === 0 ||
    c.targetCaptionAny.some((keyword) => caption.includes(keyword.toLowerCase()));
  return docOk && captionOk;
}

function upstreamOutcome(
  c: MultimodalCase,
  mapel: string,
  failure: StreamFailure,
  elapsedMs: number,
  shownCaption: string,
  shownBook: string,
): CaseOutcome {
  const status: CaseStatus = isInfraFailure(failure) ? "infra" : "fail";
  return {
    id: c.id,
    bucket: c.bucket,
    grade: c.grade,
    mapel,
    passed: false,
    status,
    figureShown: false,
    figureMatchedTarget: false,
    figureInAllSources: false,
    failureMode: status === "infra" ? "INFRA" : "UPSTREAM_ERROR",
    grounded: false,
    score: null,
    elapsedMs,
    shownCaption,
    shownBook,
    detail: formatFailure(failure),
  };
}

async function evaluateOne(ctx: Context, c: MultimodalCase): Promise<CaseOutcome> {
  const bearer = keyFor(ctx.keys, c.grade, "ask") ?? "";
  const mapelLabel = c.mapel ?? "semua";
  const messages: Array<{ role: string; content: string }> = [
    {
      role: "system",
      content: `Kamu adalah guru pendamping untuk Rani, siswa kelas ${c.grade}. Mapel: ${mapelLabel}. Jawab hanya berdasarkan buku pelajaran, dengan bahasa sederhana yang sesuai untuk siswa kelas ${c.grade}.`,
    },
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

  const allFigures = last.sources.filter((source) => Boolean(source.figure_url));
  const shownFigures = allFigures.filter((source) => source.cited);
  const targetInAll = allFigures.some((source) => matchesTarget(c, source));
  const targetShown = shownFigures.some((source) => matchesTarget(c, source));
  const firstShown = shownFigures[0];
  const shownCaption = firstShown?.figure_caption ?? "";
  const shownBook = firstShown?.title ?? "";

  if (last.error !== undefined) {
    return upstreamOutcome(c, mapelLabel, last.error, totalMs, shownCaption, shownBook);
  }

  let httpBad: string | undefined;
  if (firstShown?.figure_url) {
    const probe = await probeImage(firstShown.figure_url, ctx.fetch);
    if (!probe.ok) httpBad = probe.detail;
  }

  let failureMode: FailureMode = "PASS";
  let detail = firstShown ? `${shownBook} · ${shownCaption.slice(0, 75)}` : "0 figures";
  const forbiddenHit = shownFigures.find((source) => matchesForbidden(c, source));

  if (c.expectFigure === "forbidden") {
    if (shownFigures.length > 0) {
      failureMode = "FALSE_POSITIVE_FIGURE";
      detail = `unexpected figure: ${shownCaption.slice(0, 80)}`;
    } else if (last.grounded !== c.expectGrounded) {
      failureMode = "GROUNDING_MISMATCH";
      detail = `expected grounded=${c.expectGrounded}, got ${last.grounded} (score=${last.retrievalScore?.toFixed(3) ?? "n/a"})`;
    }
  } else if (c.expectFigure === "optional") {
    if (last.grounded !== c.expectGrounded) {
      failureMode = "GROUNDING_MISMATCH";
      detail = `expected grounded=${c.expectGrounded}, got ${last.grounded} (score=${last.retrievalScore?.toFixed(3) ?? "n/a"})`;
    } else if (forbiddenHit !== undefined) {
      failureMode = "FORBIDDEN_FIGURE_SHOWN";
      detail = `forbidden figure leaked: ${forbiddenHit.figure_caption ?? ""}`;
    } else if (httpBad !== undefined) {
      failureMode = "FIGURE_HTTP_ERROR";
      detail = httpBad;
    }
  } else {
    if (last.grounded !== c.expectGrounded) {
      failureMode = "GROUNDING_MISMATCH";
      detail = `expected grounded=${c.expectGrounded}, got ${last.grounded} (score=${last.retrievalScore?.toFixed(3) ?? "n/a"})`;
    } else if (shownFigures.length === 0) {
      failureMode = targetInAll ? "FIGURE_IN_CANDIDATES_NOT_CITED" : "NO_FIGURE_RETURNED";
      detail = targetInAll
        ? `target figure was in top-5 sources but uncited (score=${last.retrievalScore?.toFixed(3) ?? "n/a"})`
        : `0 figures in top-5 (allFigs=${allFigures.length}, score=${last.retrievalScore?.toFixed(3) ?? "n/a"})`;
    } else if (httpBad !== undefined) {
      failureMode = "FIGURE_HTTP_ERROR";
      detail = httpBad;
    } else if (CANT_SHOW_RE.test(last.text)) {
      failureMode = "CANT_SHOW_DISCLAIMER";
      detail = "model claimed it cannot show images";
    } else if (forbiddenHit !== undefined) {
      failureMode = "FORBIDDEN_FIGURE_SHOWN";
      detail = `wrong variant/forbidden figure: [${forbiddenHit.title}] ${(forbiddenHit.figure_caption ?? "").slice(0, 85)}`;
    } else if (!targetShown) {
      failureMode = "WRONG_FIGURE_SHOWN";
      detail = `off-target figure: [${shownBook}] ${shownCaption.slice(0, 85)}`;
    }
  }

  return {
    id: c.id,
    bucket: c.bucket,
    grade: c.grade,
    mapel: mapelLabel,
    passed: failureMode === "PASS",
    status: failureMode === "PASS" ? "pass" : "fail",
    figureShown: shownFigures.length > 0,
    figureMatchedTarget: targetShown,
    figureInAllSources: targetInAll,
    failureMode,
    grounded: last.grounded,
    score: last.retrievalScore,
    elapsedMs: totalMs,
    shownCaption,
    shownBook,
    detail,
  };
}

function internalOutcome(c: MultimodalCase, error: unknown): CaseOutcome {
  const detail = error instanceof Error ? error.message : String(error);
  return {
    id: c.id,
    bucket: c.bucket,
    grade: c.grade,
    mapel: c.mapel ?? "semua",
    passed: false,
    status: "fail",
    figureShown: false,
    figureMatchedTarget: false,
    figureInAllSources: false,
    failureMode: "UPSTREAM_ERROR",
    grounded: false,
    score: null,
    elapsedMs: 0,
    shownCaption: "",
    shownBook: "",
    detail: `internal error: ${detail}`,
  };
}

function pctl(values: readonly number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length))] ?? 0;
}

function renderMarkdown(results: readonly CaseOutcome[]): string {
  const buckets: readonly Bucket[] = [
    "explicit_visual",
    "proactive_visual",
    "hard_visual_description",
    "fine_grained_disambig",
    "multiturn_visual",
    "negative_ood_picture",
    "negative_abstract_text",
    "negative_qr_trap",
  ];
  const passed = results.filter((r) => r.status === "pass").length;
  const infra = results.filter((r) => r.status === "infra").length;
  const lines: string[] = [
    "# belajar.ai Multimodal Figure Retrieval Eval",
    "",
    `- **Overall Strict Pass:** ${passed}/${results.length} (${Math.round((passed / Math.max(1, results.length)) * 100)}%)`,
    `- **Infra failures:** ${infra}`,
    `- **Latency:** p50 = ${(
      pctl(
        results.map((r) => r.elapsedMs),
        50,
      ) / 1000
    ).toFixed(1)}s, p95 = ${(
      pctl(
        results.map((r) => r.elapsedMs),
        95,
      ) / 1000
    ).toFixed(1)}s`,
    "",
    "## By Bucket",
    "",
    "| Bucket | Strict Pass | Fig Shown | Target Matched |",
    "|---|---:|---:|---:|",
  ];
  for (const bucket of buckets) {
    const sub = results.filter((r) => r.bucket === bucket);
    if (sub.length === 0) continue;
    const passN = sub.filter((r) => r.status === "pass").length;
    const shownN = sub.filter((r) => r.figureShown).length;
    const matchN = sub.filter((r) => r.figureMatchedTarget).length;
    lines.push(
      `| ${bucket} | ${passN}/${sub.length} (${Math.round((passN / sub.length) * 100)}%) | ${shownN}/${sub.length} | ${matchN}/${sub.length} |`,
    );
  }

  const failCounts = new Map<FailureMode, number>();
  for (const r of results) {
    if (r.status !== "pass") failCounts.set(r.failureMode, (failCounts.get(r.failureMode) ?? 0) + 1);
  }
  lines.push("", "## Failure Mode Breakdown", "");
  if (failCounts.size === 0) {
    lines.push("- None (100% pass!)");
  } else {
    for (const [mode, count] of failCounts.entries()) lines.push(`- **${mode}:** ${count}`);
  }

  lines.push(
    "",
    "## Case Details",
    "",
    "| ID | Bucket | Gr | Result | Time | Detail |",
    "|---|---|---:|---|---:|---|",
  );
  for (const r of results) {
    lines.push(
      `| ${r.id} | ${r.bucket} | ${r.grade} | ${r.failureMode} | ${(r.elapsedMs / 1000).toFixed(1)}s | ${r.detail.replace(/\|/g, "/")} |`,
    );
  }
  return `${lines.join("\n")}\n`;
}

function readCases(): MultimodalCase[] {
  const raw = readFileSync(join(import.meta.dir, "golden-multimodal-v1.jsonl"), "utf8");
  const cases: MultimodalCase[] = [];
  for (const line of raw.split("\n")) {
    const trimmed = line.trim();
    if (trimmed.length === 0 || trimmed.startsWith("#")) continue;
    cases.push(JSON.parse(trimmed) as MultimodalCase);
  }
  return cases;
}

function selectCases(all: MultimodalCase[], opts: MultimodalOptions): MultimodalCase[] {
  let cases = all;
  if (opts.buckets !== undefined) {
    const allowed = new Set(opts.buckets);
    cases = cases.filter((c) => allowed.has(c.bucket));
  }
  if (opts.limit !== undefined) cases = cases.slice(0, opts.limit);
  return cases;
}

function configError(message: string): number {
  console.error(message);
  return 2;
}

async function main(): Promise<number> {
  const argv = process.argv.slice(2);
  const parsed = parseMultimodalArgs(argv);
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

  let all: MultimodalCase[];
  try {
    all = readCases();
  } catch (error) {
    return configError(
      `Cannot read golden-multimodal-v1.jsonl: ${error instanceof Error ? error.message : error}`,
    );
  }
  const cases = selectCases(all, opts);
  if (cases.length === 0) return configError("No case matched the filters.");

  const keys = parseClientKeys(env.EVAL_CLIENT_KEYS ?? env.PILOT_CLIENT_KEYS ?? "");
  if (keys.size === 0) {
    return configError("Set PILOT_CLIENT_KEYS / EVAL_CLIENT_KEYS or pass --env-file <path>.");
  }
  const missing = missingKeys(
    cases.map((c) => ({ grade: c.grade, capability: "ask" as const })),
    keys,
  );
  if (missing.length > 0) return configError(`Missing upstream key(s): ${missing.join(", ")}`);

  const runner = "multimodal";
  const outDir = opts.outDir ?? defaultRunDir(join(import.meta.dir, "runs"), runner, new Date());
  createRunDir(outDir);
  const startedAt = new Date().toISOString();
  const ctx: Context = {
    baseUrl,
    keys,
    fetch: { timeoutMs: opts.timeoutMs },
  };

  console.log(`Running ${cases.length} multimodal cases serially against ${baseUrl}...\n`);
  const results: CaseOutcome[] = [];
  const events: RunEvent[] = [];

  for (let i = 0; i < cases.length; i += 1) {
    const c = cases[i];
    if (c === undefined) continue;
    let result: CaseOutcome;
    try {
      result = await evaluateOne(ctx, c);
    } catch (error) {
      result = internalOutcome(c, error);
    }
    results.push(result);
    const event: RunEvent = {
      id: result.id,
      runner,
      status: result.status,
      elapsedMs: result.elapsedMs,
      bucket: result.bucket,
      ...(result.status === "pass" ? {} : { reason: result.failureMode }),
      detail: result.detail,
      at: new Date().toISOString(),
    };
    events.push(event);
    appendRunEvent(outDir, event);
    console.log(
      `[${i + 1}/${cases.length}] ${result.status === "pass" ? "PASS" : result.failureMode} ${result.id} (${(result.elapsedMs / 1000).toFixed(1)}s) | ${result.detail}`,
    );
    if (i + 1 < cases.length && opts.delayMs > 0) await Bun.sleep(opts.delayMs);
  }

  const endedAt = new Date().toISOString();
  const manifest = makeManifest({
    runner,
    gitCommit: gitCommit(join(import.meta.dir, "..")),
    startedAt,
    endedAt,
    args: argv,
    engineHost: engineHostOf(baseUrl),
    events,
  });
  writeManifest(outDir, manifest);
  const md = renderMarkdown(results);
  writeReportFiles(outDir, results, md);
  console.log(`\n${md}`);
  console.log(`Saved multimodal run to ${outDir}`);

  return runExitCode(results.map((result) => result.status));
}

if (import.meta.main) {
  process.exit(await main());
}
