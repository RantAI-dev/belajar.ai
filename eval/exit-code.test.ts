import { describe, expect, test } from "bun:test";
import { runExitCode } from "./exit-code";

describe("runner exit codes", () => {
  test("0 only when every case passed", () => {
    expect(runExitCode(["pass", "pass"])).toBe(0);
    expect(runExitCode([])).toBe(2);
  });

  test("1 when any case failed or was an outage", () => {
    expect(runExitCode(["pass", "fail"])).toBe(1);
    expect(runExitCode(["pass", "infra"])).toBe(1);
    expect(runExitCode(["fail"])).toBe(1);
  });

  test("2 for bad arguments or configuration", () => {
    expect(runExitCode(["pass"], true)).toBe(2);
  });
});
