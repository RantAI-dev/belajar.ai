import type { StreamFailure } from "./types";

/** The engine's explicit "nothing on this topic" refusal for practice generation. */
export const PRACTICE_REFUSAL_MESSAGE = "the books have nothing on this topic";
export const PIPELINE_FAILED_CODE = "pipeline_failed";
export const RETRIEVAL_DEGRADED_CODE = "retrieval_degraded";

export function formatFailure(failure: StreamFailure): string {
  const parts: string[] = [failure.kind];
  if (failure.status !== undefined) parts.push(`status ${failure.status}`);
  if (failure.code !== undefined) parts.push(`code ${failure.code}`);
  return `${parts.join(", ")}: ${failure.message}`;
}

/**
 * A refusal is only the engine saying the books have nothing on the topic. A retrieval outage
 * can carry the same transport shape, so the code must be `pipeline_failed` too.
 */
export function isPracticeRefusal(failure: StreamFailure | undefined): boolean {
  if (failure === undefined) return false;
  if (failure.message.trim() !== PRACTICE_REFUSAL_MESSAGE) return false;
  if (failure.code !== PIPELINE_FAILED_CODE) return false;
  if (failure.kind === "network" || failure.kind === "timeout") return false;
  return failure.status === undefined || failure.status === 502;
}

/**
 * An outage is not an answer. Never let it pass a refusal case: a missing key, a dead host,
 * `retrieval_degraded`, a timeout or any other 5xx all land here.
 */
export function isInfraFailure(failure: StreamFailure | undefined): boolean {
  if (failure === undefined) return false;
  if (failure.kind === "network" || failure.kind === "timeout") return true;
  if (failure.code === RETRIEVAL_DEGRADED_CODE) return true;
  if (isPracticeRefusal(failure)) return false;
  return failure.status !== undefined && failure.status >= 500;
}
