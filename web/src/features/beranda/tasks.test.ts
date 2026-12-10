import { describe, expect, test } from "bun:test";
import { type StudentAssignmentDto, tasksFromDto } from "./tasks";

const row = (
  id: string,
  state: StudentAssignmentDto["progress"]["state"],
  dueAt: string | null,
): StudentAssignmentDto => ({
  className: "7A",
  progress: { state },
  assignment: {
    id,
    classId: "c",
    createdAt: "2026-12-01T00:00:00.000Z",
    doneCount: 0,
    dueAt,
    practiceType: "mcq_normal",
    subjectId: "ipa",
    title: `Tugas ${id}`,
    topic: "Suhu",
    totalQuestions: 10,
  },
});

describe("tasksFromDto", () => {
  const now = new Date("2026-12-10T05:00:00.000Z");

  test("drops done tasks and keeps the server's order up to the limit", () => {
    const tasks = tasksFromDto(
      [
        row("a", "done", null),
        row("b", "started", null),
        row("c", "not_started", null),
        row("d", "not_started", null),
      ],
      now,
      2,
    );
    expect(tasks.map((t) => t.id)).toEqual(["b", "c"]);
    expect(tasks[0]?.started).toBe(true);
    expect(tasks[0]?.href).toBe("/latihan/tugas/b");
  });

  test("marks a passed due date and writes a future one in Jakarta time", () => {
    const [late, soon] = tasksFromDto(
      [
        row("a", "not_started", "2026-12-09T10:00:00.000Z"),
        row("b", "not_started", "2026-12-12T10:00:00.000Z"),
      ],
      now,
    );
    expect(late?.overdue).toBe(true);
    expect(late?.due).toBe("Lewat tenggat");
    expect(soon?.overdue).toBe(false);
    expect(soon?.due).toContain("17.00");
    expect(soon?.detail).toBe("7A · 10 soal");
  });
});
