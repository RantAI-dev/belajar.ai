import { type FormEvent, useEffect, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, cx, FormAlert, SelectField, TextField } from "../../ui";
import {
  type Assignment,
  type Chapter,
  dueAtFrom,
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
  readonly onCreate: (a: NewAssignment) => Promise<Result<Assignment, FormMessage>>;
  readonly onCreated: (a: Assignment) => void;
  readonly onCancel: () => void;
};

/** One assignment: which chapter, what kind of questions, how many, and by when. */
export function NewAssignmentPanel({
  loadSubjects,
  loadChapters,
  onCreate,
  onCreated,
  onCancel,
}: NewAssignmentPanelProps) {
  const [subjects, setSubjects] = useState<readonly Subject[] | null>(null);
  const [subjectId, setSubjectId] = useState("");
  const [chapters, setChapters] = useState<readonly Chapter[]>([]);
  const [chapterId, setChapterId] = useState("");
  const [title, setTitle] = useState("");
  const [titleTouched, setTitleTouched] = useState(false);
  const [type, setType] = useState<PracticeType>("mcq_normal");
  const [count, setCount] = useState<number>(10);
  const [dueDate, setDueDate] = useState("");
  const [dueTime, setDueTime] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<FormMessage | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    void loadSubjects().then((r) => {
      if (!r.ok) return setLoadError(r.error);
      setSubjects(r.value);
      setSubjectId(r.value[0]?.id ?? "");
    });
  }, [loadSubjects]);

  useEffect(() => {
    if (subjectId === "") return;
    setChapters([]);
    setChapterId("");
    void loadChapters(subjectId).then((r) => {
      if (!r.ok) return setLoadError(r.error);
      setChapters(r.value);
      setChapterId(r.value[0]?.id ?? "");
    });
  }, [subjectId, loadChapters]);

  const chapter = chapters.find((c) => c.id === chapterId);
  const subject = subjects?.find((s) => s.id === subjectId);
  // The title follows the chapter until the teacher writes their own.
  const shownTitle = titleTouched ? title : chapter ? `Latihan: ${chapter.title}` : title;

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (chapter === undefined) {
      setMessage({ form: "Pilih bab yang mau dilatih.", fields: {} });
      return;
    }
    const dueAt = dueDate === "" ? null : dueAtFrom(dueDate, dueTime);
    if (dueDate !== "" && dueAt === null) {
      setMessage({ form: null, fields: { dueAt: "Tanggalnya belum benar." } });
      return;
    }
    setBusy(true);
    setMessage(null);
    const r = await onCreate({
      title: shownTitle.trim(),
      subjectId,
      chapterId: chapter.id,
      topic: chapter.title,
      practiceType: type,
      totalQuestions: count,
      dueAt,
    });
    setBusy(false);
    if (!r.ok) return setMessage(r.error);
    onCreated(r.value);
  };

  return (
    <Card
      as="form"
      onSubmit={(e) => void submit(e)}
      aria-labelledby="tugas-baru"
      className="flex flex-col gap-4"
    >
      <h2 id="tugas-baru" className="m-0 font-display text-[22px] font-semibold">
        Beri tugas latihan
      </h2>
      {loadError !== null && <FormAlert tone="error">{loadError}</FormAlert>}
      <SelectField
        label="Mapel"
        value={subjectId}
        disabled={subjects === null}
        options={(subjects ?? []).map((s) => ({ value: s.id, label: s.name }))}
        onValueChange={setSubjectId}
        {...(message?.fields.subjectId === undefined ? {} : { error: message.fields.subjectId })}
      />
      <SelectField
        label="Bab"
        value={chapterId}
        disabled={chapters.length === 0}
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
            <Choice key={t} selected={type === t} onSelect={() => setType(t)} name="jenis">
              {practiceTypeLabel(t)}
            </Choice>
          ))}
        </div>
      </fieldset>
      <fieldset className="m-0 flex flex-col gap-2 border-0 p-0">
        <legend className="mb-2 p-0 text-[15px] font-extrabold text-ink-muted">Jumlah soal</legend>
        <div className="flex flex-wrap gap-2">
          {QUESTION_COUNTS.map((n) => (
            <Choice key={n} selected={count === n} onSelect={() => setCount(n)} name="jumlah">
              {`${n} soal`}
            </Choice>
          ))}
        </div>
      </fieldset>
      <div className="grid grid-cols-[minmax(0,1fr)_120px] gap-3">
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
          disabled={chapter === undefined}
        >
          Beri tugas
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
  onSelect,
  name,
  children,
}: {
  readonly selected: boolean;
  readonly onSelect: () => void;
  readonly name: string;
  readonly children: string;
}) {
  return (
    <label
      className={cx(
        "inline-flex min-h-11 cursor-pointer items-center rounded-chip border-2 px-3.5 text-[15px] font-extrabold has-[:focus-visible]:outline-3 has-[:focus-visible]:outline-primary",
        selected
          ? "border-primary bg-primary-soft text-primary-ink"
          : "border-line-strong hover:bg-surface-alt",
      )}
    >
      <input type="radio" name={name} checked={selected} onChange={onSelect} className="sr-only" />
      {children}
    </label>
  );
}
