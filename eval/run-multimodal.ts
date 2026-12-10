#!/usr/bin/env bun
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { UpstreamSource } from "./types";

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

const CANT_SHOW_RE =
  /(tidak|nggak|gak|belum)\s+bisa\s+(menampilkan|memperlihatkan|menunjukkan|mengirim)\s+gambar/i;

function loadEnv(envFile?: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [k, v] of Object.entries(process.env)) {
    if (v !== undefined) out[k] = v;
  }
  if (envFile !== undefined) {
    for (const line of readFileSync(envFile, "utf8").split("\n")) {
      const t = line.trim();
      if (t.length === 0 || t.startsWith("#")) continue;
      const eq = t.indexOf("=");
      if (eq <= 0) continue;
      const k = t.slice(0, eq).trim();
      const v = t
        .slice(eq + 1)
        .trim()
        .replace(/^"(.*)"$/, "$1");
      if (out[k] === undefined) out[k] = v;
    }
  }
  return out;
}

function parseKeys(raw: string): Map<string, string> {
  const m = new Map<string, string>();
  for (const entry of raw.split(",")) {
    const t = entry.trim();
    const eq = t.indexOf("=");
    if (eq > 0) m.set(t.slice(0, eq).trim(), t.slice(eq + 1).trim());
  }
  return m;
}

function matchesForbidden(c: MultimodalCase, src: UpstreamSource): boolean {
  if (c.forbidCaptionAny === undefined || c.forbidCaptionAny.length === 0) return false;
  const capText = `${src.figure_caption ?? ""} ${src.section ?? ""}`.toLowerCase();
  return c.forbidCaptionAny.some((kw) => capText.includes(kw.toLowerCase()));
}

function matchesTarget(c: MultimodalCase, src: UpstreamSource): boolean {
  if (matchesForbidden(c, src)) return false;
  const capText = `${src.figure_caption ?? ""} ${src.section ?? ""} ${src.title}`.toLowerCase();
  const docOk =
    c.targetDocContains === undefined ||
    src.title.toLowerCase().includes(c.targetDocContains.toLowerCase());
  const capOk =
    c.targetCaptionAny === undefined ||
    c.targetCaptionAny.length === 0 ||
    c.targetCaptionAny.some((kw) => capText.includes(kw.toLowerCase()));
  return docOk && capOk;
}

async function runChat(
  baseUrl: string,
  bearer: string,
  messages: ReadonlyArray<{ role: string; content: string }>,
  mapel?: string,
) {
  const started = performance.now();
  const body = mapel === undefined ? { messages } : { messages, mapel };
  const resp = await fetch(`${baseUrl}/api/v1/chat/completions`, {
    method: "POST",
    headers: { Authorization: `Bearer ${bearer}`, "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!resp.ok) {
    return {
      text: "",
      sources: [] as UpstreamSource[],
      grounded: false,
      score: null as number | null,
      elapsedMs: Math.round(performance.now() - started),
      error: `HTTP ${resp.status}`,
    };
  }
  const raw = await resp.text();
  let text = "";
  let sources: UpstreamSource[] = [];
  let grounded = false;
  let score: number | null = null;
  let error: string | undefined;
  let eventName = "message";
  for (const line of raw.split("\n")) {
    if (line.startsWith("event:")) {
      eventName = line.slice(6).trim();
      continue;
    }
    if (!line.startsWith("data:")) continue;
    const p = line.slice(5).trim();
    if (p === "[DONE]") break;
    try {
      const obj = JSON.parse(p) as Record<string, unknown>;
      if (eventName === "error") {
        const e = obj.error as Record<string, unknown> | undefined;
        error = typeof e?.message === "string" ? e.message : p;
      } else {
        const ch = obj.choices as Array<{ delta?: { content?: string } }> | undefined;
        if (typeof ch?.[0]?.delta?.content === "string") text += ch[0].delta.content;
        if (Array.isArray(obj.sources)) sources = obj.sources as UpstreamSource[];
        if (typeof obj.grounded === "boolean") grounded = obj.grounded;
        if (typeof obj.retrieval_score === "number") score = obj.retrieval_score;
      }
    } catch {
      // keepalive
    }
    eventName = "message";
  }
  return {
    text,
    sources,
    grounded,
    score,
    elapsedMs: Math.round(performance.now() - started),
    ...(error === undefined ? {} : { error }),
  };
}

async function probeImage(url: string): Promise<{ ok: boolean; detail: string }> {
  try {
    const r = await fetch(url);
    const ct = r.headers.get("content-type") ?? "";
    const bytes = (await r.arrayBuffer()).byteLength;
    return {
      ok: r.ok && ct.startsWith("image/") && bytes > 500,
      detail: `${r.status} ${ct} ${bytes}B`,
    };
  } catch (e) {
    return { ok: false, detail: String(e) };
  }
}

async function evaluateOne(
  baseUrl: string,
  keys: Map<string, string>,
  c: MultimodalCase,
): Promise<CaseOutcome> {
  const bearer = keys.get(`${c.grade}.ask`) ?? "";
  const mapelLabel = c.mapel ?? "semua";
  const messages: Array<{ role: string; content: string }> = [
    {
      role: "system",
      content: `Kamu adalah guru pendamping untuk Rani, siswa kelas ${c.grade}. Mapel: ${mapelLabel}. Jawab hanya berdasarkan buku pelajaran, dengan bahasa sederhana yang sesuai untuk siswa kelas ${c.grade}.`,
    },
  ];
  let totalMs = 0;
  let last = {
    text: "",
    sources: [] as UpstreamSource[],
    grounded: false,
    score: null as number | null,
    elapsedMs: 0,
    error: undefined as string | undefined,
  };
  for (const turn of c.turns) {
    messages.push({ role: "user", content: turn });
    last = await runChat(baseUrl, bearer, messages, c.mapel);
    totalMs += last.elapsedMs;
    messages.push({ role: "assistant", content: last.text });
    if (last.error !== undefined) break;
  }

  const allFigs = last.sources.filter((s) => Boolean(s.figure_url));
  const shownFigs = allFigs.filter((s) => s.cited);
  const targetInAll = allFigs.some((s) => matchesTarget(c, s));
  const targetShown = shownFigs.some((s) => matchesTarget(c, s));
  const firstShown = shownFigs[0];
  const shownCaption = firstShown?.figure_caption ?? "";
  const shownBook = firstShown?.title ?? "";

  if (last.error !== undefined) {
    return {
      id: c.id,
      bucket: c.bucket,
      grade: c.grade,
      mapel: mapelLabel,
      passed: false,
      figureShown: false,
      figureMatchedTarget: false,
      figureInAllSources: false,
      failureMode: "UPSTREAM_ERROR",
      grounded: last.grounded,
      score: last.score,
      elapsedMs: totalMs,
      shownCaption,
      shownBook,
      detail: last.error,
    };
  }

  // Probe HTTP 200 on first shown figure
  let httpBad: string | undefined;
  if (firstShown?.figure_url) {
    const p = await probeImage(firstShown.figure_url);
    if (!p.ok) httpBad = p.detail;
  }

  let failureMode: FailureMode = "PASS";
  let detail = firstShown ? `${shownBook} · ${shownCaption.slice(0, 75)}` : "0 figures";
  const forbiddenHit = shownFigs.find((s) => matchesForbidden(c, s));

  if (c.expectFigure === "forbidden") {
    if (shownFigs.length > 0) {
      failureMode = "FALSE_POSITIVE_FIGURE";
      detail = `unexpected figure: ${shownCaption.slice(0, 80)}`;
    } else if (last.grounded !== c.expectGrounded) {
      failureMode = "GROUNDING_MISMATCH";
      detail = `expected grounded=${c.expectGrounded}, got ${last.grounded} (score=${last.score?.toFixed(3) ?? "n/a"})`;
    }
  } else if (c.expectFigure === "optional") {
    if (last.grounded !== c.expectGrounded) {
      failureMode = "GROUNDING_MISMATCH";
      detail = `expected grounded=${c.expectGrounded}, got ${last.grounded} (score=${last.score?.toFixed(3) ?? "n/a"})`;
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
      detail = `expected grounded=${c.expectGrounded}, got ${last.grounded} (score=${last.score?.toFixed(3) ?? "n/a"})`;
    } else if (shownFigs.length === 0) {
      failureMode = targetInAll ? "FIGURE_IN_CANDIDATES_NOT_CITED" : "NO_FIGURE_RETURNED";
      detail = targetInAll
        ? `target figure was in top-5 sources but uncited (score=${last.score?.toFixed(3) ?? "n/a"})`
        : `0 figures in top-5 (allFigs=${allFigs.length}, score=${last.score?.toFixed(3) ?? "n/a"})`;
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
    figureShown: shownFigs.length > 0,
    figureMatchedTarget: targetShown,
    figureInAllSources: targetInAll,
    failureMode,
    grounded: last.grounded,
    score: last.score,
    elapsedMs: totalMs,
    shownCaption,
    shownBook,
    detail,
  };
}

function pctl(vals: readonly number[], p: number): number {
  if (vals.length === 0) return 0;
  const s = [...vals].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor((p / 100) * s.length))] ?? 0;
}

async function main() {
  const argv = process.argv.slice(2);
  let envFile: string | undefined;
  let outDir = `/tmp/belajar-mm-eval-${new Date().toISOString().replace(/[:.]/g, "-")}`;
  let delayMs = 500;
  let limit: number | undefined;
  let bucketFilter: string | undefined;
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i] === "--env-file" && argv[i + 1]) envFile = argv[++i];
    else if (argv[i] === "--out" && argv[i + 1]) outDir = argv[++i] ?? outDir;
    else if (argv[i] === "--delay-ms" && argv[i + 1]) delayMs = Number(argv[++i]);
    else if (argv[i] === "--limit" && argv[i + 1]) limit = Number(argv[++i]);
    else if (argv[i] === "--bucket" && argv[i + 1]) bucketFilter = argv[++i];
  }
  const env = loadEnv(envFile);
  const baseUrl = (
    env.EVAL_UPSTREAM_URL ??
    env.PILOT_PUBLIC_URL ??
    "http://127.0.0.1:18095"
  ).replace(/\/$/, "");
  const keys = parseKeys(env.EVAL_CLIENT_KEYS ?? env.PILOT_CLIENT_KEYS ?? "");
  let cases: MultimodalCase[] = readFileSync(
    join(import.meta.dir, "golden-multimodal-v1.jsonl"),
    "utf8",
  )
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0 && !l.startsWith("#"))
    .map((l) => JSON.parse(l) as MultimodalCase);
  if (bucketFilter !== undefined) {
    const allowed = new Set(bucketFilter.split(",").map((s) => s.trim()));
    cases = cases.filter((c) => allowed.has(c.bucket));
  }
  if (limit !== undefined && limit > 0) cases = cases.slice(0, limit);

  console.log(`Running ${cases.length} multimodal cases serially against ${baseUrl}...\n`);
  const results: CaseOutcome[] = [];
  for (let i = 0; i < cases.length; i += 1) {
    const c = cases[i];
    if (!c) continue;
    const r = await evaluateOne(baseUrl, keys, c);
    results.push(r);
    console.log(
      `[${i + 1}/${cases.length}] ${r.passed ? "PASS" : r.failureMode} ${r.id} (${(r.elapsedMs / 1000).toFixed(1)}s) | ${r.detail}`,
    );
    if (i + 1 < cases.length && delayMs > 0) await Bun.sleep(delayMs);
  }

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
  const lines: string[] = [
    "# belajar.ai Multimodal Figure Retrieval Eval",
    "",
    `- **Overall Strict Pass:** ${results.filter((r) => r.passed).length}/${results.length} (${Math.round((results.filter((r) => r.passed).length / Math.max(1, results.length)) * 100)}%)`,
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
  for (const b of buckets) {
    const sub = results.filter((r) => r.bucket === b);
    if (sub.length === 0) continue;
    const passN = sub.filter((r) => r.passed).length;
    const shownN = sub.filter((r) => r.figureShown).length;
    const matchN = sub.filter((r) => r.figureMatchedTarget).length;
    lines.push(
      `| ${b} | ${passN}/${sub.length} (${Math.round((passN / sub.length) * 100)}%) | ${shownN}/${sub.length} | ${matchN}/${sub.length} |`,
    );
  }

  const failCounts = new Map<FailureMode, number>();
  for (const r of results) {
    if (!r.passed) failCounts.set(r.failureMode, (failCounts.get(r.failureMode) ?? 0) + 1);
  }
  lines.push("", "## Failure Mode Breakdown", "");
  if (failCounts.size === 0) {
    lines.push("- None (100% pass!)");
  } else {
    for (const [mode, count] of failCounts.entries()) {
      lines.push(`- **${mode}:** ${count}`);
    }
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

  const md = `${lines.join("\n")}\n`;
  mkdirSync(outDir, { recursive: true });
  writeFileSync(join(outDir, "report.json"), JSON.stringify(results, null, 2));
  writeFileSync(join(outDir, "report.md"), md);
  console.log(`\n${md}`);
  console.log(`Saved multimodal report to ${outDir}`);
}

await main();
