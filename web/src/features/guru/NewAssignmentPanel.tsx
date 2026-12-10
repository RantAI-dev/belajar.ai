import { type FormEvent, useEffect, useRef, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, cx, FormAlert, SelectField, TextField } from "../../ui";
import {
  type Assignment,
  type Chapter,
  dueAtFrom,
  dueParts,
  isPracticeType,
  PRACTICE_TYPES,
  type PracticeType,
  practiceTypeLabel,
  QUESTION_COUNTS,
  type Subject,
} from "./classes";

export type NewAssignment = {
  readonly title: string;
  readonly subjectId: string;
  readonly chapterId: string | null;
  readonly topic: string;
  readonly practiceType: PracticeType;
  readonly totalQuestions: number;
  readonly dueAt: string | null;
};

export type NewAssignmentPanelProps = {
  readonly loadSubjects: () => Promise<Result<readonly Subject[], string>>;
  readonly loadChapters: (subjectId: string) => Promise<Result<readonly Chapter[], string>>;
  readonly onSave: (a: NewAssignment) => Promise<Result<Assignment, FormMessage>>;
  readonly onSaved: (a: Assignment) => void;
  readonly onCancel: () => void;
  /** Editing this assignment instead of making a new one. */
  readonly initial?: Assignment;
  /** A student already started it: only the title and due date may change. */
  readonly locked?: boolean;
};

/** One assignment: which chapter, what kind of questions, how many, and by when. */
export function NewAssignmentPanel({
  loadSubjects,
  loadChapters,
  onSave,
  onSaved,
  onCancel,
  initial,
  locked = false,
}: NewAssignmentPanelProps) {
  const editing = initial !== undefined;
  const due = dueParts(initial?.dueAt);
  const [subjects, setSubjects] = useState<readonly Subject[] | null>(null);
  const [subjectId, setSubjectId] = useState(initial?.subjectId ?? "");
  const [chapters, setChapters] = useState<readonly Chapter[]>([]);
  const [chapterId, setChapterId] = useState("");
  const [title, setTitle] = useState(initial?.title ?? "");
  const [titleTouched, setTitleTouched] = useState(editing);
  const [type, setType] = useState<PracticeType>(
    initial && isPracticeType(initial.practiceType) ? initial.practiceType : "mcq_normal",
  );
  const [count, setCount] = useState<number>(initial?.totalQuestions ?? 10);
  const [dueDate, setDueDate] = useState(due.date);
  const [dueTime, setDueTime] = useState(due.time);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<FormMessage | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  // The edited assignment's chapter, chosen once its subject's chapters arrive.
  const wantChapter = useRef(initial?.chapterId ?? null);

  useEffect(() => {
    void loadSubjects().then((r) => {
      if (!r.ok) return setLoadError(r.error);
      setSubjects(r.value);
      setSubjectId((current) =>
        current !== "" && r.value.some((s) => s.id === current) ? current : (r.value[0]?.id ?? ""),
      );
    });
  }, [loadSubjects]);

  useEffect(() => {
    if (subjectId === "") return;
    setChapters([]);
    setChapterId("");
    void loadChapters(subjectId).then((r) => {
      if (!r.ok) return setLoadError(r.error);
      setChapters(r.value);
      const wanted = r.value.find((c) => c.id === wantChapter.current);
      wantChapter.current = null;
      setChapterId(wanted?.id ?? r.value[0]?.id ?? "");
    });
  }, [subjectId, loadChapters]);

  const chapter = chapters.find((c) => c.id === chapterId);
  const subject = subjects?.find((s) => s.id === subjectId);
  // The title follows the chapter until the teacher writes their own.
  const shownTitle = titleTouched ? title : chapter ? `Latihan: ${chapter.title}` : title;

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!locked && chapter === undefined) {
      setMessage({ form: "Pilih bab yang mau dilatih.", fields: {} });
      return;
    }
    const dueAt = dueDate === "" ? null : dueAtFrom(dueDate, dueTime);
    if (dueDate !== "" && dueAt === null) {
      setMessage({ form: null, fields: { dueAt: "Tanggalnya belum benar." } });
      return;
    }
    // A started assignment keeps its questions exactly as they were.
    const content =
      locked && initial
        ? {
            subjectId: initial.subjectId,
            chapterId: initial.chapterId ?? null,
            topic: initial.topic,
            practiceType: isPracticeType(initial.practiceType) ? initial.practiceType : type,
            totalQuestions: initial.totalQuestions,
          }
        : {
            subjectId,
            chapterId: chapter?.id ?? null,
            topic: chapter?.title ?? "",
            practiceType: type,
            totalQuestions: count,
          };
    setBusy(true);
    setMessage(null);
    const r = await onSave({ title: shownTitle.trim(), dueAt, ...content });
    setBusy(false);
    if (!r.ok) return setMessage(r.error);
    onSaved(r.value);
  };

  return (
    <Card
      as="form"
      onSubmit={(e) => void submit(e)}
      aria-labelledby="tugas-baru"
      className="flex flex-col gap-4"
    >
      <h2 id="tugas-baru" className="m-0 font-display text-[22px] font-semibold">
        {editing ? "Ubah tugas" : "Beri tugas latihan"}
      </h2>
      {locked && (
        <p className="m-0 text-[15px] font-semibold text-ink-muted">
          Sudah ada siswa yang mulai, jadi mapel, bab, jenis dan jumlah soal dikunci. Judul dan
          tenggat tetap bisa diubah.
        </p>
      )}
      {loadError !== null && <FormAlert tone="error">{loadError}</FormAlert>}
      <SelectField
        label="Mapel"
        value={subjectId}
        disabled={subjects === null || locked}
        options={(subjects ?? []).map((s) => ({ value: s.id, label: s.name }))}
        onValueChange={setSubjectId}
        {...(message?.fields.subjectId === undefined ? {} : { error: message.fields.subjectId })}
      />
      <SelectField
        label="Bab"
        value={chapterId}
        disabled={chapters.length === 0 || locked}
        options={
          chapters.length === 0
            ? [{ value: "", label: subject ? "Memuat bab…" : "Pilih mapel dulu" }]
            : chapters.map((c) => ({ value: c.id, label: `Bab ${c.number}: ${c.title}` }))
        }
        onValueChange={setChapterId}
      />
      <TextField
        label="Judul tugas"
        value={shownTitle}
        maxLength={120}
        onValueChange={(v) => {
          setTitleTouched(true);
          setTitle(v);
        }}
        {...(message?.fields.title === undefined ? {} : { error: message.fields.title })}
      />
      <fieldset className="m-0 flex flex-col gap-2 border-0 p-0">
        <legend className="mb-2 p-0 text-[15px] font-extrabold text-ink-muted">Jenis soal</legend>
        <div className="flex flex-wrap gap-2">
          {PRACTICE_TYPES.map((t) => (
            <Choice
              key={t}
              selected={type === t}
              disabled={locked}
              onSelect={() => setType(t)}
              name="jenis"
            >
              {practiceTypeLabel(t)}
            </Choice>
          ))}
        </div>
      </fieldset>
      <fieldset className="m-0 flex flex-col gap-2 border-0 p-0">
        <legend className="mb-2 p-0 text-[15px] font-extrabold text-ink-muted">Jumlah soal</legend>
        <div className="flex flex-wrap gap-2">
          {QUESTION_COUNTS.map((n) => (
            <Choice
              key={n}
              selected={count === n}
              disabled={locked}
              onSelect={() => setCount(n)}
              name="jumlah"
            >
              {`${n} soal`}
            </Choice>
          ))}
        </div>
      </fieldset>
      <div className="grid grid-cols-[minmax(0,1fr)_150px] items-end gap-3">
        <TextField
          label="Tenggat (boleh kosong)"
          type="date"
          value={dueDate}
          onValueChange={setDueDate}
          {...(message?.fields.dueAt === undefined ? {} : { error: message.fields.dueAt })}
        />
        <TextField
          label="Jam"
          type="time"
          value={dueTime}
          disabled={dueDate === ""}
          onValueChange={setDueTime}
        />
      </div>
      {message?.form && <FormAlert tone="error">{message.form}</FormAlert>}
      <div className="flex flex-wrap gap-2">
        <Button
          type="submit"
          loading={busy}
          loadingLabel="Menyimpan…"
          disabled={!locked && chapter === undefined}
        >
          {editing ? "Simpan perubahan" : "Beri tugas"}
        </Button>
        <Button variant="ghost" onClick={onCancel}>
          Batal
        </Button>
      </div>
    </Card>
  );
}

function Choice({
  selected,
  disabled = false,
  onSelect,
  name,
  children,
}: {
  readonly selected: boolean;
  readonly disabled?: boolean;
  readonly onSelect: () => void;
  readonly name: string;
  readonly children: string;
}) {
  return (
    <label
      className={cx(
        "inline-flex min-h-11 items-center rounded-chip border-2 px-3.5 text-[15px] font-extrabold has-[:focus-visible]:outline-3 has-[:focus-visible]:outline-primary",
        disabled ? "cursor-not-allowed opacity-60" : "cursor-pointer",
        selected
          ? "border-primary bg-primary-soft text-primary-ink"
          : cx("border-line-strong", !disabled && "hover:bg-surface-alt"),
      )}
    >
      <input
        type="radio"
        name={name}
        checked={selected}
        disabled={disabled}
        onChange={onSelect}
        className="sr-only"
      />
      {children}
    </label>
  );
}
