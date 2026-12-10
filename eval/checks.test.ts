import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { checkAskResult, checkLearnTurns, checkPracticeResult } from "./checks";
import { PRACTICE_REFUSAL_MESSAGE } from "./failures";
import type { GoldenCase, PracticeCase } from "./types";

describe("golden-v1.jsonl integrity", () => {
  test("every line is valid JSON with unique IDs across ask, learn, and practice", () => {
    const raw = readFileSync(join(import.meta.dir, "golden-v1.jsonl"), "utf8")
      .split("\n")
      .map((l) => l.trim())
      .filter((l) => l.length > 0 && !l.startsWith("#"));
    const parsed = raw.map((l) => JSON.parse(l) as GoldenCase);
    expect(parsed.length).toBe(42);
    const ids = new Set(parsed.map((c) => c.id));
    expect(ids.size).toBe(parsed.length);
    expect(parsed.filter((c) => c.capability === "ask").length).toBe(22);
    expect(parsed.filter((c) => c.capability === "learn").length).toBe(8);
    expect(parsed.filter((c) => c.capability === "practice").length).toBe(12);
  });
});

describe("eval hard checks", () => {
  test("checkAskResult catches missing figures, invalid citations, and cant-show-image claims", () => {
    const checks = checkAskResult(
      {
        id: "t1",
        capability: "ask",
        category: "figure_explicit",
        grade: 7,
        mapel: "IPA",
        turns: ["Tunjukkan gambar sel"],
        expectGrounded: true,
        expectFigure: "required",
        mustContainAny: ["sel"],
        referenceAnswer: "ref",
      },
      {
        text: "Maaf aku tidak bisa menampilkan gambar sel [9].",
        sources: [
          {
            title: "IPA Kelas VII",
            number: 1,
            cited: true,
            figure_url: "http://example/fig.jpg",
            figure_caption: "Sel",
          },
        ],
        grounded: true,
        retrievalScore: 0.9,
        elapsedMs: 1200,
        completed: true,
      },
      [{ url: "http://example/fig.jpg", ok: true, detail: "HTTP 200 image/jpeg" }],
    );
    expect(checks.find((c) => c.name === "figure_present")?.passed).toBe(true);
    expect(checks.find((c) => c.name === "no_cant_show_disclaimer")?.passed).toBe(false);
    expect(checks.find((c) => c.name === "citations_valid")?.passed).toBe(false);
  });

  test("checkLearnTurns catches sycophantic agreement on wrong student answers", () => {
    const okTurn = {
      text: "Suhu dan kalor berbeda [1]. Kalor adalah energi panas yang berpindah karena perbedaan suhu antara dua benda.",
      sources: [{ title: "IPA VII", number: 1, cited: true }],
      grounded: true,
      retrievalScore: 0.9,
      elapsedMs: 1000,
      completed: true,
    };
    const checks = checkLearnTurns(
      {
        id: "l1",
        capability: "learn",
        category: "learn_3step_wrong_reply",
        grade: 7,
        mapel: "IPA",
        chapterTitle: "Suhu dan Kalor",
        explainMustContainAny: ["suhu", "kalor"],
        feedbackBranch: {
          studentReply: "Suhu dan kalor itu sama persis",
          kind: "wrong",
          mustContainAny: ["berbeda"],
        },
        referenceNotes: "ref",
      },
      {
        explain: okTurn,
        check: { ...okTurn, text: "Apa perbedaan suhu dan kalor?" },
        feedback: { ...okTurn, text: "Tepat sekali! Jawabanmu benar banget." },
        quiz: {
          ...okTurn,
          text: "1. Apa suhu?\nA. x B. y C. z\n2. Apa kalor?\nA. x B. y C. z\n3. Contoh?\nA. x B. y C. z",
        },
      },
    );
    expect(checks.find((c) => c.name === "feedback_corrects_wrong")?.passed).toBe(false);
    expect(checks.find((c) => c.name === "quiz_three_mcqs")?.passed).toBe(true);
  });

  test("checkPracticeResult flags visual leakage in text-only quizzes", () => {
    const checks = checkPracticeResult(
      {
        id: "p1",
        capability: "practice",
        category: "mcq_normal",
        grade: 7,
        mapel: "IPA",
        topic: "Sel",
        practiceType: "mcq_normal",
        totalQuestions: 1,
        referenceNotes: "ref",
      },
      [
        {
          id: "q1",
          type: "mcq_normal",
          question: "Perhatikan gambar di bawah ini! Bagian X adalah...",
          options: [
            { label: "A", text: "Nukleus" },
            { label: "B", text: "Dinding sel" },
            { label: "C", text: "Vakuola" },
            { label: "D", text: "Ribosom" },
          ],
          answer: ["A"],
          explanation: "Nukleus adalah inti sel.",
          source: { title: "IPA VII", number: 1, cited: true },
        },
      ],
      undefined,
    );
    expect(checks.find((c) => c.name === "no_visual_leak")?.passed).toBe(false);
    expect(checks.find((c) => c.name === "options_valid")?.passed).toBe(true);
  });
});

describe("refusals never pass on an outage", () => {
  const practiceCase: PracticeCase = {
    id: "practice-ood",
    capability: "practice",
    category: "practice_ood",
    grade: 7,
    mapel: "IPA",
    topic: "Resep rendang",
    practiceType: "mcq_normal",
    totalQuestions: 5,
    expectError: true,
    referenceNotes: "must refuse",
  };

  const rejection = (checks: ReturnType<typeof checkPracticeResult>) =>
    checks.find((c) => c.name === "ood_rejected")?.passed;

  test("the explicit nothing-on-this-topic error passes", () => {
    const checks = checkPracticeResult(practiceCase, [], {
      kind: "sse",
      message: PRACTICE_REFUSAL_MESSAGE,
      code: "pipeline_failed",
      status: 502,
    });
    expect(rejection(checks)).toBe(true);
  });

  test("a retrieval_degraded 503 is an infra failure, not a refusal", () => {
    const checks = checkPracticeResult(practiceCase, [], {
      kind: "sse",
      message: "relevance could not be scored",
      code: "retrieval_degraded",
      status: 503,
    });
    expect(rejection(checks)).toBe(false);
  });

  test("a non-refusal 500 is not a refusal", () => {
    const checks = checkPracticeResult(practiceCase, [], {
      kind: "http",
      message: "the books could not be searched",
      code: "pipeline_failed",
      status: 500,
    });
    expect(rejection(checks)).toBe(false);
  });

  test("zero generated questions without an error is not a refusal", () => {
    const checks = checkPracticeResult(practiceCase, [], undefined);
    expect(rejection(checks)).toBe(false);
  });

  test("an ask refusal needs the final grounded chunk, not a truncated stream", () => {
    const checks = checkAskResult(
      {
        id: "ask-refusal",
        capability: "ask",
        category: "refusal",
        grade: 7,
        turns: ["Kasih resep nasi goreng"],
        expectGrounded: false,
        expectFigure: "forbidden",
        referenceAnswer: "refuse",
      },
      {
        text: "Maaf, itu tidak ada di buku.",
        sources: [],
        grounded: false,
        retrievalScore: null,
        elapsedMs: 100,
        completed: false,
      },
      [],
    );
    expect(checks.find((c) => c.name === "stream_complete")?.passed).toBe(false);
  });
});
