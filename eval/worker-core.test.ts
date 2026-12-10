import { describe, expect, test } from "bun:test";
import { commitFrom, finishBody, parseClaim, runnerArgs } from "./worker-core";

test("commitFrom takes the first hash of a deploy note", () => {
  expect(commitFrom("server+web: 47f5b3e feat/engine-phase0; engine: b6da5ef\n")).toBe("47f5b3e");
  expect(commitFrom("no hash here")).toBe("");
});

describe("parseClaim", () => {
  test("accepts a smoke or golden run", () => {
    expect(parseClaim({ id: "r1", kind: "smoke" })).toEqual({ id: "r1", kind: "smoke" });
    expect(parseClaim({ id: "r1", kind: "dance" })).toBeUndefined();
    expect(parseClaim(null)).toBeUndefined();
  });
});

describe("runnerArgs", () => {
  test("only a smoke run passes --smoke", () => {
    expect(runnerArgs("smoke", "e.env", "out")).toEqual(["--smoke", "--env-file", "e.env", "--out", "out"]);
    expect(runnerArgs("golden", "e.env", "out")).toEqual(["--env-file", "e.env", "--out", "out"]);
  });
});

describe("finishBody", () => {
  const manifest = { gitCommit: "abc", engineHost: "127.0.0.1:1", timedOut: true };

  test("a run that wrote its report succeeded, even with failing cases", () => {
    const body = finishBody(
      manifest,
      [
        {
          id: "ask-1",
          capability: "ask",
          category: "factual",
          grade: 7,
          status: "fail",
          elapsedMs: 12.6,
          checks: [{ name: "grounded", passed: false, detail: "x" }],
          preview: "p",
          reason: "grounded",
        },
        { id: "broken" },
      ],
      1,
    );
    expect(body.succeeded).toBe(true);
    expect(body.timedOut).toBe(true);
    expect(body.cases).toHaveLength(1);
    expect(body.cases[0]?.elapsedMs).toBe(13);
    expect(body.cases[0]?.checks[0]).toEqual({ name: "grounded", passed: false, detail: "x" });
  });

  test("a run that wrote nothing failed with a machine reason", () => {
    expect(finishBody(undefined, undefined, 2).error).toBe("runner_config_error");
    expect(finishBody(undefined, undefined, 137).error).toBe("runner_exit_137");
    expect(finishBody(undefined, undefined, null).succeeded).toBe(false);
    expect(finishBody(undefined, undefined, null, "runner_spawn_failed").error).toBe("runner_spawn_failed");
  });

  test("long text is cut to the server's limits", () => {
    const body = finishBody(manifest, [{ id: "a", status: "pass", preview: "x".repeat(5000) }], 0);
    expect(Array.from(body.cases[0]?.preview ?? "")).toHaveLength(4000);
  });
});
