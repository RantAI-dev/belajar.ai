import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { SMOKE_DEADLINE_MS, SMOKE_IDS } from "./smoke";
import type { GoldenCase } from "./types";

function golden(): readonly GoldenCase[] {
  return readFileSync(join(import.meta.dir, "golden-v1.jsonl"), "utf8")
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith("#"))
    .map((line) => JSON.parse(line) as GoldenCase);
}

describe("smoke selection", () => {
  test("every smoke id exists in golden-v1.jsonl", () => {
    const ids = new Set(golden().map((c) => c.id));
    for (const id of SMOKE_IDS) expect(ids.has(id)).toBe(true);
  });

  test("the list stays small and spans ask, learn and practice", () => {
    expect(SMOKE_IDS.length).toBeGreaterThanOrEqual(8);
    expect(SMOKE_IDS.length).toBeLessThanOrEqual(10);
    const cases = golden().filter((c) => SMOKE_IDS.includes(c.id));
    const capabilities = new Set(cases.map((c) => c.capability));
    expect(capabilities.has("ask")).toBe(true);
    expect(capabilities.has("learn")).toBe(true);
    expect(capabilities.has("practice")).toBe(true);
  });

  test("it covers a refusal, a figure and practice generate+grade", () => {
    const cases = golden().filter((c) => SMOKE_IDS.includes(c.id));
    const refusal = cases.some(
      (c) =>
        (c.capability === "ask" && !c.expectGrounded) ||
        (c.capability === "practice" && c.expectError === true),
    );
    const figure = cases.some((c) => c.capability === "ask" && c.expectFigure === "required");
    const grading = cases.some((c) => c.capability === "practice" && c.verifyGrading === true);
    expect(refusal).toBe(true);
    expect(figure).toBe(true);
    expect(grading).toBe(true);
  });

  test("the whole run keeps its 120 second deadline", () => {
    expect(SMOKE_DEADLINE_MS).toBe(120_000);
  });
});
