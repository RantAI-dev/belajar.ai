import { describe, expect, test } from "bun:test";
import {
  attentionOf,
  type ClassMember,
  dueAtFrom,
  dueParts,
  dueText,
  lastActiveText,
  progressText,
} from "./classes";

// Thursday 2026-12-10, 16:00 WIB.
const NOW = new Date("2026-12-10T09:00:00.000Z");

const member: ClassMember = {
  studentId: "s1",
  username: "rani",
  nickname: "Rani",
  pending: false,
  joinedAt: "2026-12-01T00:00:00.000Z",
  lastActiveAt: "2026-12-10T02:00:00.000Z",
  practiceWeek: 2,
  scoreMonth: 85,
  assignmentsDone: 1,
};

describe("lastActiveText", () => {
  test("counts Jakarta calendar days", () => {
    expect(lastActiveText("2026-12-10T00:30:00.000Z", NOW)).toBe("Hari ini");
    // 2026-12-09 23:30 WIB is yesterday in Jakarta though under 24 hours ago.
    expect(lastActiveText("2026-12-09T16:30:00.000Z", NOW)).toBe("Kemarin");
    expect(lastActiveText("2026-12-07T09:00:00.000Z", NOW)).toBe("3 hari lalu");
    expect(lastActiveText("2026-11-20T09:00:00.000Z", NOW)).toBe("2 minggu lalu");
    expect(lastActiveText(null, NOW)).toBe("Belum pernah");
  });
});

describe("attentionOf", () => {
  test("puts a missing activation before inactivity before a low score", () => {
    expect(attentionOf(member, NOW)).toBeNull();
    expect(attentionOf({ ...member, pending: true, lastActiveAt: null }, NOW)).toBe("pending");
    expect(attentionOf({ ...member, lastActiveAt: "2026-12-02T09:00:00.000Z" }, NOW)).toBe(
      "inactive",
    );
    expect(attentionOf({ ...member, lastActiveAt: null }, NOW)).toBe("inactive");
    expect(attentionOf({ ...member, scoreMonth: 40 }, NOW)).toBe("struggling");
    expect(attentionOf({ ...member, scoreMonth: null }, NOW)).toBeNull();
  });
});

describe("due dates", () => {
  test("reads the form's date and time as Jakarta time", () => {
    expect(dueAtFrom("2026-12-20", "17:00")).toBe("2026-12-20T10:00:00.000Z");
    expect(dueAtFrom("2026-12-20", "")).toBe("2026-12-20T16:59:00.000Z");
    expect(dueAtFrom("", "17:00")).toBeNull();
  });

  test("says when a due date has passed", () => {
    expect(dueText("2026-12-09T10:00:00.000Z", NOW)).toBe("Lewat tenggat");
    expect(dueText("2026-12-20T10:00:00.000Z", NOW)).toMatch(/^Tenggat /);
    expect(dueText(null, NOW)).toBeNull();
  });
});

test("progressText", () => {
  expect(progressText({ state: "done", correct: 4, total: 5 })).toBe("4/5 benar");
  expect(progressText({ state: "not_started" })).toBe("Belum mulai");
});

describe("dueParts", () => {
  test("reads a stored due date back as the Jakarta date and time the form shows", () => {
    expect(dueParts("2026-12-20T10:00:00.000Z")).toEqual({ date: "2026-12-20", time: "17:00" });
    expect(dueParts("2026-12-20T20:30:00.000Z")).toEqual({ date: "2026-12-21", time: "03:30" });
    expect(dueParts(null)).toEqual({ date: "", time: "" });
  });

  test("round-trips with dueAtFrom", () => {
    const { date, time } = dueParts("2026-12-20T10:00:00.000Z");
    expect(dueAtFrom(date, time)).toBe("2026-12-20T10:00:00.000Z");
  });
});
