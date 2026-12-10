import { describe, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  appendRunEvent,
  countStatuses,
  createRunDir,
  defaultRunDir,
  makeManifest,
  readRunEvents,
  utcStamp,
  writeManifest,
  writeReportFiles,
} from "./run-store";
import type { RunEvent } from "./types";

function event(id: string, status: RunEvent["status"]): RunEvent {
  return {
    id,
    runner: "golden",
    status,
    elapsedMs: 10,
    at: "2026-12-10T13:20:00.000Z",
  };
}

describe("run storage", () => {
  test("uses a sortable UTC directory name", () => {
    const now = new Date("2026-12-10T13:20:00.123Z");
    expect(utcStamp(now)).toBe("2026-12-10T13-20-00Z");
    expect(defaultRunDir("/runs", "golden", now)).toBe("/runs/2026-12-10T13-20-00Z-golden");
  });

  test("counts pass, fail and infra separately", () => {
    expect(countStatuses([event("a", "pass"), event("b", "fail"), event("c", "infra")])).toEqual({
      total: 3,
      pass: 1,
      fail: 1,
      infra: 1,
    });
  });

  test("the manifest keeps counts and no key or full environment", () => {
    const manifest = makeManifest({
      runner: "golden",
      gitCommit: "abc123",
      startedAt: "2026-12-10T13:20:00.000Z",
      endedAt: "2026-12-10T13:21:00.000Z",
      args: ["--only", "ask"],
      engineHost: "127.0.0.1:18095",
      events: [event("a", "pass"), event("b", "infra")],
      deadlineMs: 55_000,
    });
    expect(manifest.caseCount).toBe(2);
    expect(manifest.counts).toEqual({ total: 2, pass: 1, fail: 0, infra: 1 });
    expect(manifest.engineHost).toBe("127.0.0.1:18095");
    expect(JSON.stringify(manifest)).not.toContain("Bearer");
  });

  test("writes one event line per case and reads the run back", () => {
    const dir = mkdtempSync(join(tmpdir(), "belajar-run-"));
    try {
      createRunDir(dir);
      appendRunEvent(dir, event("a", "pass"));
      appendRunEvent(dir, event("b", "fail"));
      writeManifest(
        dir,
        makeManifest({
          runner: "golden",
          gitCommit: null,
          startedAt: "2026-12-10T13:20:00.000Z",
          endedAt: "2026-12-10T13:21:00.000Z",
          args: [],
          engineHost: "localhost",
          events: [event("a", "pass"), event("b", "fail")],
        }),
      );
      writeReportFiles(dir, [{ id: "a" }], "# report\n");

      const lines = readFileSync(join(dir, "events.jsonl"), "utf8")
        .split("\n")
        .filter((line) => line.length > 0);
      expect(lines).toHaveLength(2);
      expect(readRunEvents(dir).map((e) => e.id)).toEqual(["a", "b"]);
      const manifest = JSON.parse(readFileSync(join(dir, "manifest.json"), "utf8")) as {
        caseCount: number;
      };
      expect(manifest.caseCount).toBe(2);
      expect(readFileSync(join(dir, "report.md"), "utf8")).toBe("# report\n");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("a truncated event line does not hide the rest of the run", () => {
    const dir = mkdtempSync(join(tmpdir(), "belajar-run-"));
    try {
      createRunDir(dir);
      writeFileSync(
        join(dir, "events.jsonl"),
        `${JSON.stringify(event("a", "pass"))}\n{"id":"broke"\n${JSON.stringify(event("b", "infra"))}\n`,
      );
      expect(readRunEvents(dir).map((e) => e.id)).toEqual(["a", "b"]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
