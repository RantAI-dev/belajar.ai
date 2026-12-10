/**
 * The small set a change must pass before it is worth a full run: one factual ask, one figure,
 * one multi-turn, one LaTeX answer, one refusal, one guided lesson, one practice set that also
 * exercises grading, and one practice refusal.
 */
export const SMOKE_IDS: readonly string[] = [
  "ask-factual-01",
  "ask-math-01",
  "ask-fig-explicit-01",
  "ask-multiturn-02",
  "ask-refusal-01",
  "learn-ipa8-pernapasan",
  "practice-normal-ipa7",
  "practice-ood-01",
];

/** The whole smoke run must finish inside this window; going over is an infra failure. */
export const SMOKE_DEADLINE_MS = 55_000;
