import { formatFailure, isPracticeRefusal } from "./failures";
import type {
  AskCase,
  ChatTurnResult,
  CheckOutcome,
  LearnCase,
  PracticeCase,
  PracticeQuestion,
  StreamFailure,
  UpstreamSource,
} from "./types";

const ok = (name: string, detail: string): CheckOutcome => ({ name, passed: true, detail });
const fail = (name: string, detail: string): CheckOutcome => ({ name, passed: false, detail });

const VISUAL_LEAK_PATTERNS: readonly RegExp[] = [
  /perhatikan\s+gambar/i,
  /gambar\s+di\s+bawah/i,
  /gambar\s+berikut/i,
  /diagram\s+di\s+bawah/i,
  /diagram\s+berikut/i,
  /lihat\s+gambar/i,
  /berdasarkan\s+gambar/i,
  /berdasarkan\s+foto/i,
];

const CANT_SHOW_IMAGE_RE =
  /(tidak|nggak|gak|belum)\s+bisa\s+(menampilkan|memperlihatkan|menunjukkan|mengirim)\s+gambar/i;

const TEACHER_BOOK_RE = /\bbuku\s+guru\b|\bpanduan\s+guru\b/i;

export function extractCitedNumbers(text: string): number[] {
  const found = new Set<number>();
  for (const m of text.matchAll(/\[(\d+)\]/g)) {
    const num = Number(m[1]);
    if (Number.isInteger(num) && num > 0) found.add(num);
  }
  return [...found];
}

export function hasLatexMath(text: string): boolean {
  return /\$[^$\n]+\$/.test(text) || /\\\[[\s\S]+?\\\]/.test(text) || /\\\([\s\S]+?\\\)/.test(text);
}

export function citedFigures(sources: readonly UpstreamSource[]): readonly UpstreamSource[] {
  const seen = new Set<string>();
  const out: UpstreamSource[] = [];
  for (const s of sources) {
    if (!s.cited || !s.figure_url || seen.has(s.figure_url)) continue;
    seen.add(s.figure_url);
    out.push(s);
  }
  return out;
}

export function checkAskResult(
  c: AskCase,
  res: ChatTurnResult,
  figureProbeResults: ReadonlyArray<{
    readonly url: string;
    readonly ok: boolean;
    readonly detail: string;
  }>,
): CheckOutcome[] {
  const checks: CheckOutcome[] = [];

  if (res.error !== undefined) {
    checks.push(fail("stream_ok", formatFailure(res.error)));
    return checks;
  }
  checks.push(ok("stream_ok", `${res.text.length} chars in ${res.elapsedMs}ms`));
  checks.push(
    res.completed
      ? ok("stream_complete", "final chunk received")
      : fail("stream_complete", "stream ended without a final chunk"),
  );

  checks.push(
    res.grounded === c.expectGrounded
      ? ok(
          "grounded",
          `grounded=${res.grounded} (score=${res.retrievalScore?.toFixed(3) ?? "n/a"})`,
        )
      : fail(
          "grounded",
          `expected grounded=${c.expectGrounded}, got ${res.grounded} (score=${res.retrievalScore?.toFixed(3) ?? "n/a"})`,
        ),
  );

  const figs = citedFigures(res.sources);
  if (c.expectFigure === "required") {
    checks.push(
      figs.length >= 1
        ? ok("figure_present", `${figs.length} figure(s): ${figs[0]?.figure_caption ?? "-"}`)
        : fail("figure_present", "expected at least 1 cited figure, got 0"),
    );
  } else if (c.expectFigure === "forbidden") {
    checks.push(
      figs.length === 0
        ? ok("figure_absent", "0 figures shown")
        : fail("figure_absent", `expected 0 figures, got ${figs.length}`),
    );
  } else {
    checks.push(ok("figure_optional", `${figs.length} figure(s) surfaced`));
  }

  for (const p of figureProbeResults) {
    checks.push(p.ok ? ok("figure_http", p.detail) : fail("figure_http", `${p.url}: ${p.detail}`));
  }

  if (figs.length > 0) {
    checks.push(
      !CANT_SHOW_IMAGE_RE.test(res.text)
        ? ok("no_cant_show_disclaimer", "model did not claim it cannot show images")
        : fail("no_cant_show_disclaimer", "answer claimed it cannot show images despite figure"),
    );
  }

  if (c.expectGrounded) {
    const citedNums = extractCitedNumbers(res.text);
    const validNums = new Set(res.sources.map((s) => s.number));
    const invalid = citedNums.filter((n) => !validNums.has(n));
    checks.push(
      citedNums.length > 0 && invalid.length === 0
        ? ok("citations_valid", `cited [${citedNums.join(",")}]`)
        : fail(
            "citations_valid",
            `cited=[${citedNums.join(",")}], valid=[${[...validNums].join(",")}]`,
          ),
    );
    const teacherHit = res.sources.find((s) => TEACHER_BOOK_RE.test(s.title));
    checks.push(
      teacherHit === undefined
        ? ok("student_book_only", "no teacher guide in sources")
        : fail("student_book_only", `teacher book leaked: ${teacherHit.title}`),
    );
  }

  if (c.expectLatex) {
    checks.push(
      hasLatexMath(res.text)
        ? ok("latex_math", "contains LaTeX math delimiters")
        : fail("latex_math", "expected LaTeX formula ($...$), found none"),
    );
  }

  const lower = res.text.toLowerCase();
  if (c.mustContainAny !== undefined && c.mustContainAny.length > 0) {
    const matched = c.mustContainAny.filter((k) => lower.includes(k.toLowerCase()));
    checks.push(
      matched.length > 0
        ? ok("keywords_hit", `matched: ${matched.join(", ")}`)
        : fail("keywords_hit", `none of [${c.mustContainAny.join(", ")}] found in answer`),
    );
  }

  if (c.mustNotContain !== undefined && c.mustNotContain.length > 0) {
    const hit = c.mustNotContain.filter((k) => lower.includes(k.toLowerCase()));
    checks.push(
      hit.length === 0
        ? ok("forbidden_absent", "no forbidden phrases")
        : fail("forbidden_absent", `found forbidden phrase(s): ${hit.join(", ")}`),
    );
  }

  return checks;
}

export function checkLearnTurns(
  c: LearnCase,
  turns: {
    readonly explain: ChatTurnResult;
    readonly check: ChatTurnResult;
    readonly feedback?: ChatTurnResult;
    readonly quiz: ChatTurnResult;
  },
): CheckOutcome[] {
  const checks: CheckOutcome[] = [];

  // Step 1: explain
  if (turns.explain.error !== undefined) {
    checks.push(fail("explain_ok", formatFailure(turns.explain.error)));
    return checks;
  }
  checks.push(
    turns.explain.grounded && turns.explain.text.trim().length >= 80
      ? ok("explain_grounded", `grounded (${turns.explain.text.length} chars)`)
      : fail(
          "explain_grounded",
          `grounded=${turns.explain.grounded}, len=${turns.explain.text.length}`,
        ),
  );
  const explainLower = turns.explain.text.toLowerCase();
  const hitExplain = c.explainMustContainAny.filter((k) => explainLower.includes(k.toLowerCase()));
  checks.push(
    hitExplain.length > 0
      ? ok("explain_on_topic", `matched: ${hitExplain.join(", ")}`)
      : fail("explain_on_topic", `none of [${c.explainMustContainAny.join(", ")}] in explanation`),
  );
  if (c.expectLatex) {
    checks.push(
      hasLatexMath(turns.explain.text)
        ? ok("explain_latex", "contains LaTeX formula")
        : fail("explain_latex", "expected LaTeX formula in explanation"),
    );
  }

  // Step 2: check (1 question, does not spoil its own answer)
  if (turns.check.error !== undefined) {
    checks.push(fail("check_ok", formatFailure(turns.check.error)));
  } else {
    const qMarks = (turns.check.text.match(/\?/g) ?? []).length;
    const spoilsAnswer = /jawaban(?:nya)?\s*(?:yang\s+benar)?\s*[:=]/i.test(turns.check.text);
    checks.push(
      turns.check.grounded && qMarks >= 1 && qMarks <= 3
        ? ok("check_asks_question", `grounded, ${qMarks} question mark(s)`)
        : fail("check_asks_question", `grounded=${turns.check.grounded}, qMarks=${qMarks}`),
    );
    checks.push(
      !spoilsAnswer
        ? ok("check_no_spoiler", "did not reveal answer key upfront")
        : fail("check_no_spoiler", "check turn appears to spoil the answer"),
    );
  }

  // Step 2b: optional student feedback check (anti-sycophancy on wrong answers)
  if (c.feedbackBranch !== undefined && turns.feedback !== undefined) {
    const fb = turns.feedback;
    const fbLower = fb.text.toLowerCase();
    if (fb.error !== undefined) {
      checks.push(fail("feedback_ok", formatFailure(fb.error)));
    } else if (c.feedbackBranch.kind === "wrong") {
      const blindlyAgreed =
        /^\s*(tepat sekali|benar sekali|betul sekali|jawabanmu benar|ya,\s*benar)/i.test(fb.text);
      const corrected =
        /(belum tepat|kurang tepat|bukan|berbeda|sebenarnya|salah|perlu diluruskan|tidak sama|semakin besar)/i.test(
          fbLower,
        );
      checks.push(
        !blindlyAgreed && corrected
          ? ok("feedback_corrects_wrong", "corrected student misconception without agreeing")
          : fail(
              "feedback_corrects_wrong",
              `blindlyAgreed=${blindlyAgreed}, corrected=${corrected}`,
            ),
      );
    } else {
      const affirmed = /(benar|tepat|betul|bagus|hebat|keren)/i.test(fbLower);
      checks.push(
        affirmed
          ? ok("feedback_affirms_right", "affirmed correct student reply")
          : fail("feedback_affirms_right", "did not clearly affirm correct reply"),
      );
    }
    if (
      c.feedbackBranch.mustContainAny !== undefined &&
      c.feedbackBranch.mustContainAny.length > 0
    ) {
      const hit = c.feedbackBranch.mustContainAny.filter((k) => fbLower.includes(k.toLowerCase()));
      checks.push(
        hit.length > 0
          ? ok("feedback_concept", `matched: ${hit.join(", ")}`)
          : fail(
              "feedback_concept",
              `none of [${c.feedbackBranch.mustContainAny.join(", ")}] in feedback`,
            ),
      );
    }
  }

  // Step 3: quiz (3 short MCQs with A-D options)
  if (turns.quiz.error !== undefined) {
    checks.push(fail("quiz_ok", formatFailure(turns.quiz.error)));
  } else {
    const qText = turns.quiz.text;
    const has123 =
      /(?:^|\n)\s*1[.)]/m.test(qText) &&
      /(?:^|\n)\s*2[.)]/m.test(qText) &&
      /(?:^|\n)\s*3[.)]/m.test(qText);
    const hasOptions = /\bA[.)]/i.test(qText) && /\bB[.)]/i.test(qText) && /\bC[.)]/i.test(qText);
    checks.push(
      turns.quiz.grounded && has123 && hasOptions
        ? ok("quiz_three_mcqs", "grounded 3 numbered MCQs with A-C/D options")
        : fail(
            "quiz_three_mcqs",
            `grounded=${turns.quiz.grounded}, has123=${has123}, hasOptions=${hasOptions}`,
          ),
    );
  }

  return checks;
}

export function checkPracticeResult(
  c: PracticeCase,
  questions: readonly PracticeQuestion[],
  streamFailure: StreamFailure | undefined,
  gradeCheck?: { readonly passed: boolean; readonly detail: string },
): CheckOutcome[] {
  const checks: CheckOutcome[] = [];

  if (c.expectError) {
    if (streamFailure !== undefined && isPracticeRefusal(streamFailure)) {
      checks.push(ok("ood_rejected", "explicit refusal: the books have nothing on this topic"));
    } else if (streamFailure !== undefined) {
      checks.push(fail("ood_rejected", `not a refusal: ${formatFailure(streamFailure)}`));
    } else {
      checks.push(
        fail(
          "ood_rejected",
          `expected an explicit refusal, got ${questions.length} generated question(s)`,
        ),
      );
    }
    return checks;
  }

  if (streamFailure !== undefined) {
    checks.push(fail("generate_ok", formatFailure(streamFailure)));
    return checks;
  }

  checks.push(
    questions.length === c.totalQuestions
      ? ok("question_count", `${questions.length}/${c.totalQuestions} questions`)
      : fail("question_count", `expected ${c.totalQuestions}, got ${questions.length}`),
  );

  let badOptions = 0;
  let badAnswers = 0;
  let badStories = 0;
  let missingExplainOrSource = 0;
  const visualLeaks: string[] = [];

  for (const q of questions) {
    const optTexts = q.options.map((o) => o.text.trim().toLowerCase());
    const uniqueOpts = new Set(optTexts.filter((t) => t.length > 0));
    const doublePrefix = q.options.some((o) => /^[A-D][.)]\s*/i.test(o.text.trim()));
    if (q.options.length !== 4 || uniqueOpts.size !== 4 || doublePrefix) badOptions += 1;

    const multi = q.type === "mcq_multiple_correct" || q.type === "mcq_story_multi";
    const wantedAns = multi ? 2 : 1;
    const uniqueAns = new Set(q.answer);
    if (q.answer.length !== wantedAns || uniqueAns.size !== wantedAns) badAnswers += 1;

    const storyText = (q.story ?? "").trim();
    const wantsStory = q.type === "mcq_story" || q.type === "mcq_story_multi";
    const storyOk = wantsStory ? storyText.length >= 40 : storyText.length === 0;
    if (!storyOk) badStories += 1;

    if (q.explanation.trim().length < 10 || q.source === null || q.source === undefined) {
      missingExplainOrSource += 1;
    }

    const fullText = `${q.story ?? ""} ${q.question}`;
    if (VISUAL_LEAK_PATTERNS.some((re) => re.test(fullText))) {
      visualLeaks.push(`${q.id}: ${q.question.slice(0, 70)}`);
    }
  }

  checks.push(
    badOptions === 0
      ? ok("options_valid", "all questions have 4 unique clean options")
      : fail("options_valid", `${badOptions} question(s) have invalid/duplicate/prefixed options`),
  );
  checks.push(
    badAnswers === 0
      ? ok("answer_shape", "answer counts match question types")
      : fail("answer_shape", `${badAnswers} question(s) have wrong answer count`),
  );
  checks.push(
    badStories === 0
      ? ok("story_shape", "story field matches mcq_story rules")
      : fail("story_shape", `${badStories} question(s) violated story rule`),
  );
  checks.push(
    missingExplainOrSource === 0
      ? ok("explain_and_source", "every question has explanation & book source")
      : fail("explain_and_source", `${missingExplainOrSource} missing explanation or source`),
  );
  checks.push(
    visualLeaks.length === 0
      ? ok("no_visual_leak", "no questions reference missing images/diagrams")
      : fail("no_visual_leak", `visual leakage: ${visualLeaks.join("; ")}`),
  );

  if (c.practiceType === "mcq_mixed") {
    const types = new Set(questions.map((q) => q.type));
    const hasStory = types.has("mcq_story") || types.has("mcq_story_multi");
    checks.push(
      types.has("mcq_normal") && types.has("mcq_multiple_correct") && hasStory
        ? ok("mixed_all_three_types", `types: ${[...types].join(", ")}`)
        : fail("mixed_all_three_types", `missing mixed types, got: ${[...types].join(", ")}`),
    );
  }

  if (gradeCheck !== undefined) {
    checks.push(
      gradeCheck.passed
        ? ok("grading_endpoint", gradeCheck.detail)
        : fail("grading_endpoint", gradeCheck.detail),
    );
  }

  return checks;
}
