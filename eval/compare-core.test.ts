import { describe, expect, test } from "bun:test";
import { compareExitCode, diffRuns, renderDiff } from "./compare-core";
import type { RunEvent } from "./types";

function event(id: string, status: RunEvent["status"], at = "2026-01-01T00:00:00.000Z"): RunEvent {
  return { id, runner: "golden", status, elapsedMs: 1, at };
}

describe("run comparison", () => {
  test("matches cases by id and reports every kind of flip", () => {
    const before = [
      event("a", "pass"),
      event("b", "fail"),
      event("c", "pass"),
      event("only-a", "pass"),
    ];
    const after = [
      event("a", "fail"),
      event("b", "pass"),
      event("c", "infra"),
      event("only-b", "pass"),
    ];
    const diff = diffRuns(before, after);
    expect(diff.flips).toEqual([
      { id: "a", from: "pass", to: "fail" },
      { id: "b", from: "fail", to: "pass" },
      { id: "c", from: "pass", to: "infra" },
    ]);
    expect(diff.onlyA).toEqual(["only-a"]);
    expect(diff.onlyB).toEqual(["only-b"]);
    expect(diff.countsA).toEqual({ total: 4, pass: 3, fail: 1, infra: 0 });
    expect(diff.countsB).toEqual({ total: 4, pass: 2, fail: 1, infra: 1 });
  });

  test("exit 1 only when a pass regressed", () => {
    const regression = diffRuns([event("a", "pass")], [event("a", "fail")]);
    expect(compareExitCode(regression)).toBe(1);
    const toInfra = diffRuns([event("a", "pass")], [event("a", "infra")]);
    expect(compareExitCode(toInfra)).toBe(1);
    const improvement = diffRuns([event("a", "fail")], [event("a", "pass")]);
    expect(compareExitCode(improvement)).toBe(0);
    expect(compareExitCode(diffRuns([event("a", "fail")], [event("a", "infra")]))).toBe(0);
  });

  test("the last event for an id wins", () => {
    const diff = diffRuns(
      [event("a", "fail"), event("a", "pass")],
      [event("a", "pass")],
    );
    expect(diff.flips).toEqual([]);
    expect(diff.countsA).toEqual({ total: 1, pass: 1, fail: 0, infra: 0 });
  });

  test("renders a markdown table with counts and flips", () => {
    const md = renderDiff(
      diffRuns([event("a", "pass")], [event("a", "fail")]),
      "run-a",
      "run-b",
    );
    expect(md).toContain("| Case | A | B |");
    expect(md).toContain("| a | pass | fail |");
    expect(md).toContain("Regressions (pass -> fail/infra):** 1");
  });
});
