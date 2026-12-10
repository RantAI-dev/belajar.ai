import { asRecord, failureFromError, type FetchOptions, postJson } from "./http";
import type { ChatTurnResult, StreamFailure, UpstreamSource } from "./types";

export type SseFrame = {
  readonly event: string;
  readonly data: string;
};

/** The engine's frames are one `event:` line and one `data:` line; keep that contract small. */
export function parseSse(raw: string): SseFrame[] {
  const frames: SseFrame[] = [];
  let event = "message";
  for (const line of raw.split(/\r?\n/)) {
    if (line.startsWith("event:")) {
      event = line.slice(6).trim();
      continue;
    }
    if (!line.startsWith("data:")) continue;
    const data = line.slice(5).trim();
    if (data.length > 0) frames.push({ event, data });
    event = "message";
  }
  return frames;
}

/** An `event: error` body is `{"error":{"message","code"},"status":N}`. */
export function streamFailureFromFrame(
  frame: Record<string, unknown>,
  raw: string,
): StreamFailure {
  const error = asRecord(frame.error);
  const message = typeof error?.message === "string" ? error.message : raw;
  const code = typeof error?.code === "string" ? error.code : undefined;
  const status = typeof frame.status === "number" ? frame.status : undefined;
  return {
    kind: "sse",
    message,
    ...(code === undefined ? {} : { code }),
    ...(status === undefined ? {} : { status }),
  };
}

export function blankChatResult(elapsedMs: number, failure?: StreamFailure): ChatTurnResult {
  return {
    text: "",
    sources: [],
    grounded: false,
    retrievalScore: null,
    elapsedMs,
    completed: false,
    ...(failure === undefined ? {} : { error: failure }),
  };
}

export function parseSources(raw: unknown): readonly UpstreamSource[] {
  if (!Array.isArray(raw)) return [];
  const out: UpstreamSource[] = [];
  for (const item of raw) {
    const rec = asRecord(item);
    if (rec === undefined) continue;
    const title = typeof rec.title === "string" ? rec.title : "";
    const number = typeof rec.number === "number" ? rec.number : 0;
    const cited = typeof rec.cited === "boolean" ? rec.cited : false;
    out.push({
      title,
      number,
      cited,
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
    });
  }
  return out;
}

export async function callChat(
  baseUrl: string,
  bearer: string,
  messages: ReadonlyArray<{ readonly role: string; readonly content: string }>,
  mapel: string | undefined,
  opts: FetchOptions,
): Promise<ChatTurnResult> {
  const started = performance.now();
  const body = mapel === undefined ? { messages } : { messages, mapel };
  const posted = await postJson(`${baseUrl}/api/v1/chat/completions`, bearer, body, opts);
  const elapsed = (): number => Math.round(performance.now() - started);
  if (!posted.ok) return blankChatResult(elapsed(), posted.failure);

  let raw: string;
  try {
    raw = await posted.response.text();
  } catch (error) {
    return blankChatResult(elapsed(), failureFromError(error));
  }

  let text = "";
  let sources: readonly UpstreamSource[] = [];
  let grounded = false;
  let retrievalScore: number | null = null;
  let completed = false;

  for (const frame of parseSse(raw)) {
    if (frame.data === "[DONE]") continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(frame.data);
    } catch {
      continue; // keepalive or a frame we do not speak
    }
    const obj = asRecord(parsed);
    if (obj === undefined) continue;
    if (frame.event === "error") {
      return blankChatResult(elapsed(), streamFailureFromFrame(obj, frame.data));
    }
    const choices = Array.isArray(obj.choices) ? obj.choices : [];
    const delta = asRecord(asRecord(choices[0])?.delta);
    const piece = delta?.content;
    if (typeof piece === "string") text += piece;
    if (Array.isArray(obj.sources)) sources = parseSources(obj.sources);
    if (typeof obj.grounded === "boolean") {
      grounded = obj.grounded;
      completed = true;
    }
    if (typeof obj.retrieval_score === "number") retrievalScore = obj.retrieval_score;
  }

  return {
    text,
    sources,
    grounded,
    retrievalScore,
    elapsedMs: elapsed(),
    completed,
  };
}
