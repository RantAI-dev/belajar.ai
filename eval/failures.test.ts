import { describe, expect, test } from "bun:test";
import {
  isInfraFailure,
  isPracticeRefusal,
  PRACTICE_REFUSAL_MESSAGE,
  RETRIEVAL_DEGRADED_CODE,
} from "./failures";
import type { StreamFailure } from "./types";

const refusal: StreamFailure = {
  kind: "sse",
  message: PRACTICE_REFUSAL_MESSAGE,
  code: "pipeline_failed",
  status: 502,
};

describe("failure classification", () => {
  test("only the exact nothing-on-this-topic pipeline error is a refusal", () => {
    expect(isPracticeRefusal(refusal)).toBe(true);
    expect(isPracticeRefusal({ ...refusal, message: "the books could not be searched" })).toBe(
      false,
    );
    expect(isPracticeRefusal({ ...refusal, code: RETRIEVAL_DEGRADED_CODE, status: 503 })).toBe(
      false,
    );
    expect(isPracticeRefusal(undefined)).toBe(false);
  });

  test("outages are infra, never refusals", () => {
    expect(
      isInfraFailure({ kind: "sse", message: "x", code: RETRIEVAL_DEGRADED_CODE, status: 503 }),
    ).toBe(true);
    expect(isInfraFailure({ kind: "network", message: "ECONNREFUSED" })).toBe(true);
    expect(isInfraFailure({ kind: "timeout", message: "timed out" })).toBe(true);
    expect(
      isInfraFailure({
        kind: "sse",
        message: "the books could not be searched",
        code: "pipeline_failed",
        status: 502,
      }),
    ).toBe(true);
    expect(isInfraFailure({ kind: "http", message: "boom", status: 500 })).toBe(true);
  });

  test("a refusal and an ordinary client error are not infra", () => {
    expect(isInfraFailure(refusal)).toBe(false);
    expect(isInfraFailure({ kind: "http", message: "bad request", status: 400 })).toBe(false);
  });
});
