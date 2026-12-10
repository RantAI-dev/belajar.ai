// A teacher's classes as the teacher area shows them: who needs a look, what is due, how far each
// student got with an assignment.
import type { components } from "../../contracts/api.gen";

export type Class = components["schemas"]["ClassDto"];
export type ClassMember = components["schemas"]["ClassMemberDto"];
export type ClassDetail = components["schemas"]["ClassDetailDto"];
export type Assignment = components["schemas"]["AssignmentDto"];
export type AssignmentDetail = components["schemas"]["AssignmentDetailDto"];
export type AssignmentProgress = components["schemas"]["AssignmentProgressDto"];
export type AddedStudent = components["schemas"]["AddedClassStudentDto"];
export type Subject = components["schemas"]["SubjectDto"];
export type Chapter = components["schemas"]["ChapterDto"];

/** The kinds a teacher may assign: the same three a student picks from in Latihan. */
export const PRACTICE_TYPES = ["mcq_normal", "mcq_story", "mcq_mixed"] as const;
export type PracticeType = (typeof PRACTICE_TYPES)[number];

const PRACTICE_TYPE_LABEL: Readonly<Record<string, string>> = {
  mcq_normal: "Pilihan ganda",
  mcq_multiple_correct: "Pilihan ganda (lebih dari 1 benar)",
  mcq_story: "Soal cerita",
  mcq_mixed: "Campuran",
};

export const isPracticeType = (t: string): t is PracticeType =>
  (PRACTICE_TYPES as readonly string[]).includes(t);

export const practiceTypeLabel = (type: string): string => PRACTICE_TYPE_LABEL[type] ?? type;

export const QUESTION_COUNTS = [5, 10, 15] as const;

const DAY_MS = 24 * 60 * 60 * 1000;

/** Whole calendar days between two instants in Jakarta time; 0 is the same day. */
const daysBetween = (earlier: Date, later: Date): number => {
  const day = (d: Date) => Math.floor((d.getTime() + 7 * 60 * 60 * 1000) / DAY_MS);
  return day(later) - day(earlier);
};

/** "Hari ini", "Kemarin", "3 hari lalu", "2 minggu lalu", or "Belum pernah". */
export const lastActiveText = (iso: string | null | undefined, now: Date): string => {
  if (!iso) return "Belum pernah";
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return "Belum pernah";
  const days = Math.max(0, daysBetween(at, now));
  if (days === 0) return "Hari ini";
  if (days === 1) return "Kemarin";
  if (days < 14) return `${days} hari lalu`;
  return `${Math.floor(days / 7)} minggu lalu`;
};

/** What makes a student worth a teacher's look, most urgent first; `null` when nothing does. */
export type Attention = "pending" | "inactive" | "struggling";

export const ATTENTION_LABEL: Readonly<Record<Attention, string>> = {
  pending: "Belum aktivasi",
  inactive: "Tidak aktif 7+ hari",
  struggling: "Skor di bawah 60",
};

export const attentionOf = (m: ClassMember, now: Date): Attention | null => {
  if (m.pending) return "pending";
  const last = m.lastActiveAt ? new Date(m.lastActiveAt) : null;
  if (last === null || daysBetween(last, now) >= 7) return "inactive";
  if (m.scoreMonth !== null && m.scoreMonth !== undefined && m.scoreMonth < 60) return "struggling";
  return null;
};

const DUE = new Intl.DateTimeFormat("id-ID", {
  weekday: "short",
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "Asia/Jakarta",
});

/** "Tenggat Sab, 20 Des 17.00", "Lewat tenggat", or `null` without a due date. */
export const dueText = (iso: string | null | undefined, now: Date): string | null => {
  if (!iso) return null;
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return null;
  return at.getTime() < now.getTime() ? "Lewat tenggat" : `Tenggat ${DUE.format(at)}`;
};

export const progressText = (p: AssignmentProgress): string => {
  if (p.state === "done") return `${p.correct ?? 0}/${p.total ?? 0} benar`;
  if (p.state === "started") return "Sedang mengerjakan";
  return "Belum mulai";
};

/** Members who did the assignment over members, for the line under its title. */
export const doneShare = (a: Pick<Assignment, "doneCount">, members: number): string =>
  members === 0 ? "Belum ada siswa" : `${a.doneCount}/${members} sudah mengerjakan`;

/** A due date picked in the form ("2026-12-20", "17:00"), read as Jakarta time. */
export const dueAtFrom = (date: string, time: string): string | null => {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) return null;
  const clock = /^\d{2}:\d{2}$/.test(time) ? time : "23:59";
  const at = new Date(`${date}T${clock}:00+07:00`);
  return Number.isNaN(at.getTime()) ? null : at.toISOString();
};

const DUE_PARTS = new Intl.DateTimeFormat("en-CA", {
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
  timeZone: "Asia/Jakarta",
});

/** A stored due date back into the form's fields, in Jakarta time; empty without one. */
export const dueParts = (iso: string | null | undefined): { date: string; time: string } => {
  const at = iso ? new Date(iso) : null;
  if (at === null || Number.isNaN(at.getTime())) return { date: "", time: "" };
  const part = (type: Intl.DateTimeFormatPartTypes) =>
    DUE_PARTS.formatToParts(at).find((p) => p.type === type)?.value ?? "";
  return {
    date: `${part("year")}-${part("month")}-${part("day")}`,
    time: `${part("hour")}:${part("minute")}`,
  };
};
