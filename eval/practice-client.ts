import { asRecord, failureFromError, type FetchOptions, postJson } from "./http";
import {
  type GradeResponse,
  normalizePracticeQuestions,
  parseGradeResponse,
} from "./practice-wire";
import { parseSse, streamFailureFromFrame } from "./sse";
import type { PracticeQuestion, StreamFailure } from "./types";

export type GenerateOutcome = {
  readonly questions: readonly PracticeQuestion[];
  readonly failure?: StreamFailure;
};

export type GradeOutcome =
  | { readonly ok: true; readonly response: GradeResponse }
  | { readonly ok: false; readonly failure: StreamFailure };

export async function generatePractice(
  baseUrl: string,
  bearer: string,
  input: {
    readonly topic: string;
    readonly mapel: string;
    readonly practice_type: string;
    readonly total_questions: number;
  },
  opts: FetchOptions,
): Promise<GenerateOutcome> {
  const posted = await postJson(`${baseUrl}/api/v1/practice/generate`, bearer, input, opts);
  if (!posted.ok) return { questions: [], failure: posted.failure };

  let raw: string;
  try {
    raw = await posted.response.text();
  } catch (error) {
    return { questions: [], failure: failureFromError(error) };
  }

  let questions: PracticeQuestion[] = [];
  let failure: StreamFailure | undefined;
  for (const frame of parseSse(raw)) {
    if (frame.data === "[DONE]") continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(frame.data);
    } catch {
      continue;
    }
    const obj = asRecord(parsed);
    if (obj === undefined) continue;
    if (frame.event === "error") {
      failure = streamFailureFromFrame(obj, frame.data);
      break;
    }
    if (frame.event === "result" && Array.isArray(obj.questions)) {
      questions = normalizePracticeQuestions(obj.questions);
    }
  }
  return { questions, ...(failure === undefined ? {} : { failure }) };
}

export async function gradePractice(
  baseUrl: string,
  bearer: string,
  questions: readonly PracticeQuestion[],
  answers: ReadonlyArray<{
    readonly question_id: string;
    readonly selected: readonly string[];
  }>,
  opts: FetchOptions,
): Promise<GradeOutcome> {
  const posted = await postJson(
    `${baseUrl}/api/v1/practice/grade`,
    bearer,
    { practice: { questions }, answers },
    opts,
  );
  if (!posted.ok) return { ok: false, failure: posted.failure };
  try {
    const parsed: unknown = await posted.response.json();
    const response = parseGradeResponse(parsed);
    if (response === undefined) {
      return {
        ok: false,
        failure: { kind: "http", message: "grade response was not an object" },
      };
    }
    return { ok: true, response };
  } catch (error) {
    return { ok: false, failure: failureFromError(error) };
  }
}
