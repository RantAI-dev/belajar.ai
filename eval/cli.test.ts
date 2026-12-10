import { describe, expect, test } from "bun:test";
import { parseMultimodalArgs, parseRunnerArgs } from "./cli";

const defaults = { dataset: "/eval/golden-v1.jsonl", delayMs: 1000, timeoutMs: 120000 };

describe("runner arguments", () => {
  test("the default run has no filters and no output override", () => {
    const parsed = parseRunnerArgs([], defaults);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.value.dataset).toBe(defaults.dataset);
    expect(parsed.value.delayMs).toBe(1000);
    expect(parsed.value.smoke).toBe(false);
    expect(parsed.value.outDir).toBeUndefined();
  });

  test("unknown flags and bad values are refused", () => {
    expect(parseRunnerArgs(["--nope"], defaults).ok).toBe(false);
    expect(parseRunnerArgs(["--only", "math"], defaults).ok).toBe(false);
    expect(parseRunnerArgs(["--limit", "0"], defaults).ok).toBe(false);
    expect(parseRunnerArgs(["--delay-ms", "-1"], defaults).ok).toBe(false);
    expect(parseRunnerArgs(["--out"], defaults).ok).toBe(false);
  });

  test("smoke runs the fixed list, so filters are refused", () => {
    expect(parseRunnerArgs(["--smoke", "--only", "ask"], defaults).ok).toBe(false);
    expect(parseRunnerArgs(["--smoke", "--limit", "3"], defaults).ok).toBe(false);
    const parsed = parseRunnerArgs(["--smoke", "--out", "/tmp/run"], defaults);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.value.smoke).toBe(true);
    expect(parsed.value.outDir).toBe("/tmp/run");
  });

  test("accepts the normal filters", () => {
    const parsed = parseRunnerArgs(
      ["--only", "practice", "--id", "practice-normal", "--limit", "2", "--delay-ms", "0"],
      defaults,
    );
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.value.only).toBe("practice");
    expect(parsed.value.idPrefix).toBe("practice-normal");
    expect(parsed.value.limit).toBe(2);
    expect(parsed.value.delayMs).toBe(0);
  });
});

describe("multimodal arguments", () => {
  test("accepts bucket, limit and output", () => {
    const parsed = parseMultimodalArgs(["--bucket", "explicit_visual,mm-mt", "--limit", "3"]);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.value.buckets).toEqual(["explicit_visual", "mm-mt"]);
    expect(parsed.value.limit).toBe(3);
  });

  test("refuses unknown flags and bad limits", () => {
    expect(parseMultimodalArgs(["--smoke"]).ok).toBe(false);
    expect(parseMultimodalArgs(["--limit", "x"]).ok).toBe(false);
    expect(parseMultimodalArgs(["--bucket", ""]).ok).toBe(false);
  });
});
