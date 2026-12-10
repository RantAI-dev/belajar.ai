// Assignments from the student's teachers, as Beranda lists them: what is still open, soonest due first.
import type { components } from "../../contracts/api.gen";

export type StudentAssignmentDto = components["schemas"]["StudentAssignmentDto"];

export type TaskItem = {
  readonly id: string;
  readonly title: string;
  readonly subjectId: string;
  /** "7A IPA · 10 soal". */
  readonly detail: string;
  /** "Tenggat Sab, 20 Des 17.00", "Lewat tenggat", or `null` without a due date. */
  readonly due: string | null;
  readonly overdue: boolean;
  readonly started: boolean;
  readonly href: string;
};

const DUE = new Intl.DateTimeFormat("id-ID", {
  weekday: "short",
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "Asia/Jakarta",
});

/** Where a task opens: the assignment's own start page makes or resumes its set. */
export const taskHref = (assignmentId: string): string => `/latihan/tugas/${assignmentId}`;

/** Open tasks only (a done one lives in Progres), at most `limit`, in the server's order. */
export const tasksFromDto = (
  rows: readonly StudentAssignmentDto[],
  now: Date,
  limit = 3,
): readonly TaskItem[] =>
  rows
    .filter((r) => r.progress.state !== "done")
    .slice(0, limit)
    .map(({ assignment: a, className, progress }) => {
      const at = a.dueAt ? new Date(a.dueAt) : null;
      const valid = at !== null && !Number.isNaN(at.getTime());
      const overdue = valid && at.getTime() < now.getTime();
      return {
        id: a.id,
        title: a.title,
        subjectId: a.subjectId,
        detail: `${className} · ${a.totalQuestions} soal`,
        due: !valid ? null : overdue ? "Lewat tenggat" : `Tenggat ${DUE.format(at)}`,
        overdue,
        started: progress.state === "started",
        href: taskHref(a.id),
      };
    });
