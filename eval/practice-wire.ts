import { asRecord } from "./http";
import type { PracticeOption, PracticeQuestion, UpstreamSource } from "./types";

const LABELS = ["A", "B", "C", "D"] as const;

type GradeQuestion = {
  readonly question_id?: string;
  readonly correct?: boolean;
};

/** The engine's grade response; `results` is only the old wire shape kept as a fallback. */
export type GradeResponse = {
  readonly questions?: readonly GradeQuestion[];
  readonly results?: readonly GradeQuestion[];
  readonly score?: number;
};

export type GradeCheck = {
  readonly passed: boolean;
  readonly detail: string;
};

function normalizeOptions(raw: unknown): PracticeOption[] {
  const out: PracticeOption[] = [];
  if (Array.isArray(raw)) {
    for (let i = 0; i < raw.length; i += 1) {
      const fallback = LABELS[i] ?? String(i + 1);
      const item = raw[i];
      if (typeof item === "string") {
        out.push({ label: fallback, text: item });
      } else {
        const rec = asRecord(item);
        if (rec === undefined || typeof rec.text !== "string") continue;
        out.push({
          label: typeof rec.label === "string" ? rec.label.toUpperCase() : fallback,
          text: rec.text,
        });
      }
    }
    return out;
  }
  const map = asRecord(raw);
  if (map === undefined) return out;
  const entries = Object.entries(map)
    .filter((entry): entry is [string, string] => typeof entry[1] === "string")
    .sort(([a], [b]) => a.localeCompare(b));
  for (const [label, text] of entries) out.push({ label: label.toUpperCase(), text });
  return out;
}

function normalizeAnswer(raw: unknown): string[] {
  if (typeof raw === "string") {
    const label = raw.trim().toUpperCase();
    return label.length === 0 ? [] : [label];
  }
  if (!Array.isArray(raw)) return [];
  const out: string[] = [];
  for (const item of raw) {
    if (typeof item !== "string") continue;
    const label = item.trim().toUpperCase();
    if (label.length > 0) out.push(label);
  }
  return out;
}

function normalizeStory(rec: Record<string, unknown>): string | null {
  const raw = rec.scenario ?? rec.story;
  return typeof raw === "string" && raw.trim().length > 0 ? raw : null;
}

/** The engine renamed the wire types; the checks speak the old semantic names. */
function normalizeType(wireType: unknown, story: string | null, answerCount: number): string {
  if (
    wireType === "mcq_normal" ||
    wireType === "mcq_multiple_correct" ||
    wireType === "mcq_story" ||
    wireType === "mcq_story_multi"
  ) {
    return wireType;
  }
  const multi = wireType === "mcq_multi" || (wireType === undefined && answerCount > 1);
  if (story !== null) return multi ? "mcq_story_multi" : "mcq_story";
  return multi ? "mcq_multiple_correct" : "mcq_normal";
}

function normalizeSource(raw: unknown): UpstreamSource | null {
  const rec = asRecord(raw);
  if (rec === undefined) return null;
  return {
    title: typeof rec.title === "string" ? rec.title : "",
    number: typeof rec.number === "number" ? rec.number : 0,
    cited: typeof rec.cited === "boolean" ? rec.cited : true,
    ...(typeof rec.section === "string" || rec.section === null ? { section: rec.section } : {}),
    ...(typeof rec.documentId === "string" || rec.documentId === null
      ? { documentId: rec.documentId }
      : {}),
    ...(typeof rec.page === "number" || rec.page === null ? { page: rec.page } : {}),
    ...(typeof rec.page_url === "string" || rec.page_url === null
      ? { page_url: rec.page_url }
      : {}),
    ...(typeof rec.figure_url === "string" || rec.figure_url === null
      ? { figure_url: rec.figure_url }
      : {}),
    ...(typeof rec.figure_caption === "string" || rec.figure_caption === null
      ? { figure_caption: rec.figure_caption }
      : {}),
  };
}

/**
 * Reads both the engine's `result` event (`question_id`, `options` map, `answer_key`,
 * `pembahasan`) and the older Elise shape (`id`, `options` array, `answer`, `explanation`).
 */
export function normalizePracticeQuestions(raw: unknown): PracticeQuestion[] {
  if (!Array.isArray(raw)) return [];
  const out: PracticeQuestion[] = [];
  for (let i = 0; i < raw.length; i += 1) {
    const rec = asRecord(raw[i]);
    if (rec === undefined) continue;
    const id =
      typeof rec.question_id === "string"
        ? rec.question_id
        : typeof rec.id === "string"
          ? rec.id
          : `q${i + 1}`;
    const story = normalizeStory(rec);
    const answer = normalizeAnswer(rec.answer_key ?? rec.answer);
    const source = normalizeSource(rec.source);
    out.push({
      id,
      type: normalizeType(rec.type, story, answer.length),
      story,
      question: typeof rec.question === "string" ? rec.question : "",
      options: normalizeOptions(rec.options),
      answer,
      explanation:
        typeof rec.pembahasan === "string"
          ? rec.pembahasan
          : typeof rec.explanation === "string"
            ? rec.explanation
            : "",
      source,
    });
  }
  return out;
}

function parseGradeQuestions(raw: unknown): readonly GradeQuestion[] | undefined {
  if (!Array.isArray(raw)) return undefined;
  const out: GradeQuestion[] = [];
  for (const item of raw) {
    const rec = asRecord(item);
    if (rec === undefined) continue;
    out.push({
      ...(typeof rec.question_id === "string" ? { question_id: rec.question_id } : {}),
      ...(typeof rec.correct === "boolean" ? { correct: rec.correct } : {}),
    });
  }
  return out;
}

export function parseGradeResponse(raw: unknown): GradeResponse | undefined {
  const rec = asRecord(raw);
  if (rec === undefined) return undefined;
  const questions = parseGradeQuestions(rec.questions);
  const results = parseGradeQuestions(rec.results);
  return {
    ...(questions === undefined ? {} : { questions }),
    ...(results === undefined ? {} : { results }),
    ...(typeof rec.score === "number" ? { score: rec.score } : {}),
  };
}

/** `questions[].correct` first; `results` is the old fallback. */
export function gradeCorrectness(
  response: GradeResponse,
): readonly boolean[] | undefined {
  if (response.questions !== undefined) {
    return response.questions.map((q) => q.correct === true);
  }
  if (response.results !== undefined) {
    return response.results.map((q) => q.correct === true);
  }
  return undefined;
}

function scoreLabel(response: GradeResponse): string {
  return response.score === undefined ? "?" : String(response.score);
}

export function evaluateGrading(input: {
  readonly total: number;
  readonly allRight: GradeResponse;
  readonly allWrong: GradeResponse;
  readonly partial: GradeResponse;
}): GradeCheck {
  const { total, allRight, allWrong, partial } = input;
  const expectedPartial = Math.round(100 / total);
  const right = gradeCorrectness(allRight);
  const wrong = gradeCorrectness(allWrong);
  const one = gradeCorrectness(partial);

  const rightOk =
    right !== undefined &&
    right.length === total &&
    right.every((correct) => correct) &&
    allRight.score === 100;
  const wrongOk =
    wrong !== undefined &&
    wrong.length === total &&
    wrong.every((correct) => !correct) &&
    allWrong.score === 0;
  const oneOk =
    one !== undefined &&
    one.length === total &&
    one.filter((correct) => correct).length === 1 &&
    partial.score === expectedPartial;

  const detail = `allRight=${scoreLabel(allRight)}/100, allWrong=${scoreLabel(allWrong)}/100, oneOf${total}=${scoreLabel(partial)}/${expectedPartial}`;
  return { passed: rightOk && wrongOk && oneOk, detail };
}
