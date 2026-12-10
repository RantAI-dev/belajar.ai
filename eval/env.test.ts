import { describe, expect, test } from "bun:test";
import { engineHostOf, missingKeys, parseClientKeys, resolveBaseUrl } from "./env";

describe("runner environment", () => {
  test("the manifest host carries no scheme, path, user or key", () => {
    expect(engineHostOf("https://user:secret@engine.example:8443/api/v1?key=abc")).toBe(
      "engine.example:8443",
    );
    expect(engineHostOf("not a url")).toBe("invalid");
  });

  test("keys parse from the comma-separated env value", () => {
    const keys = parseClientKeys("7.ask=abc, 8.learn=def,,broken");
    expect(keys.get("7.ask")).toBe("abc");
    expect(keys.get("8.learn")).toBe("def");
    expect(keys.size).toBe(2);
  });

  test("missing keys name the grade and capability that are absent", () => {
    const keys = parseClientKeys("7.ask=abc");
    expect(
      missingKeys(
        [
          { grade: 7, capability: "ask" },
          { grade: 7, capability: "practice" },
          { grade: 8, capability: "learn" },
        ],
        keys,
      ),
    ).toEqual(["7.practice", "8.learn"]);
  });

  test("the base URL comes from env or the local default", () => {
    expect(resolveBaseUrl({})).toBe("http://127.0.0.1:18095");
    expect(resolveBaseUrl({ EVAL_UPSTREAM_URL: "http://localhost:9000/" })).toBe(
      "http://localhost:9000",
    );
    expect(resolveBaseUrl({ EVAL_UPSTREAM_URL: "nope" })).toBeUndefined();
  });
});
