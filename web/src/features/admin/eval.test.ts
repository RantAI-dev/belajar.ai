import { describe, expect, test } from "bun:test";
import {
  capabilityScores,
  changeOf,
  countsAsPass,
  type EvalCase,
  runDuration,
  runErrorText,
} from "./eval";

const base: EvalCase = {
  caseId: "ask-1",
  capability: "ask",
  category: "factual",
  grade: 7,
  status: "pass",
  elapsedMs: 1000,
  reason: null,
  preview: "",
  checks: [],
  previousStatus: null,
  review: null,
};

describe("changeOf", () => {
  test("names a case that passed last run and fails now, and the reverse", () => {
    expect(changeOf({ status: "fail", previousStatus: "pass" })).toBe("regressed");
    expect(changeOf({ status: "infra", previousStatus: "pass" })).toBe("regressed");
    expect(changeOf({ status: "pass", previousStatus: "fail" })).toBe("fixed");
    expect(changeOf({ status: "pass", previousStatus: "pass" })).toBeNull();
    expect(changeOf({ status: "fail", previousStatus: null })).toBeNull();
    expect(changeOf({ status: "fail", previousStatus: "infra" })).toBeNull();
  });
});

describe("capabilityScores", () => {
  test("counts a failure reviewed as the check's mistake as a pass", () => {
    const reviewed: EvalCase = {
      ...base,
      caseId: "ask-2",
      status: "fail",
      review: {
        verdict: "check_wrong",
        note: "",
        reviewer: "a",
        reviewedAt: "2026-12-10T00:00:00.000Z",
      },
    };
    expect(countsAsPass(reviewed)).toBe(true);
    const scores = capabilityScores([
      { ...base, capability: "practice" },
      reviewed,
      { ...base, caseId: "ask-3", status: "infra" },
    ]);
    expect(scores).toEqual([
      { capability: "ask", passed: 1, total: 2 },
      { capability: "practice", passed: 1, total: 1 },
    ]);
  });
});

describe("runDuration", () => {
  test("reads minutes and seconds, nothing while running", () => {
    expect(
      runDuration({ startedAt: "2026-12-10T09:25:31.000Z", endedAt: "2026-12-10T09:26:35.400Z" }),
    ).toBe("1 mnt 4 dtk");
    expect(runDuration({ startedAt: "2026-12-10T09:25:31.000Z", endedAt: null })).toBeNull();
  });
});

test("runErrorText names the known reasons", () => {
  expect(runErrorText("worker_lost")).toBe("Worker berhenti di tengah jalan.");
  expect(runErrorText(null)).toBeNull();
});
