import { useCallback, useEffect, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import {
  AppLink,
  ArrowLeftIcon,
  Button,
  Card,
  cx,
  ErrorState,
  FormAlert,
  LoadingState,
} from "../../ui";
import {
  type Assignment,
  type AssignmentDetail,
  type AssignmentProgress,
  type Chapter,
  dueText,
  practiceTypeLabel,
  progressText,
  type Subject,
} from "./classes";
import { type NewAssignment, NewAssignmentPanel } from "./NewAssignmentPanel";

export type AssignmentScreenProps = {
  readonly load: () => Promise<Result<AssignmentDetail, string>>;
  readonly loadSubjects: () => Promise<Result<readonly Subject[], string>>;
  readonly loadChapters: (subjectId: string) => Promise<Result<readonly Chapter[], string>>;
  readonly save: (a: NewAssignment) => Promise<Result<Assignment, FormMessage>>;
  readonly remove: () => Promise<Result<null, string>>;
  /** Where to go once it is deleted: back to its class. */
  readonly onRemoved: () => void;
  readonly backHref: string;
};

type Data =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "ready"; readonly detail: AssignmentDetail };

const STATE_ORDER: Readonly<Record<AssignmentProgress["state"], number>> = {
  not_started: 0,
  started: 1,
  done: 2,
};

/** One assignment, student by student: who has not started, who is on it, and who scored what. */
export function AssignmentScreen({
  load,
  loadSubjects,
  loadChapters,
  save,
  remove,
  onRemoved,
  backHref,
}: AssignmentScreenProps) {
  const [data, setData] = useState<Data>({ kind: "loading" });
  const [mode, setMode] = useState<"view" | "edit" | "confirm-delete">("view");
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const now = new Date();

  const refresh = useCallback(async () => {
    const r = await load();
    setData(r.ok ? { kind: "ready", detail: r.value } : { kind: "failed", message: r.error });
  }, [load]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const back = (
    <AppLink
      href={backHref}
      className="inline-flex min-h-11 items-center gap-2 self-start rounded-chip font-extrabold text-primary-ink hover:underline focus-visible:outline-3 focus-visible:outline-primary"
    >
      <ArrowLeftIcon className="size-5" />
      Kembali ke kelas
    </AppLink>
  );

  if (data.kind !== "ready") {
    return (
      <div className="flex flex-col gap-5">
        {back}
        {data.kind === "loading" ? (
          <LoadingState text="Memuat tugas…" />
        ) : (
          <Card>
            <ErrorState message={data.message} onRetry={() => void refresh()} />
          </Card>
        )}
      </div>
    );
  }

  const { assignment: a, members } = data.detail;
  const due = dueText(a.dueAt, now);
  const done = members.filter((m) => m.progress.state === "done");
  const average =
    done.length === 0
      ? null
      : Math.round(
          (done.reduce(
            (sum, m) => sum + (m.progress.correct ?? 0) / Math.max(1, m.progress.total ?? 0),
            0,
          ) /
            done.length) *
            100,
        );
  const started = members.some((m) => m.progress.state !== "not_started");
  const removeNow = async () => {
    setDeleting(true);
    setDeleteError(null);
    const r = await remove();
    setDeleting(false);
    if (!r.ok) return setDeleteError(r.error);
    onRemoved();
  };
  const rows = [...members].sort(
    (x, y) =>
      STATE_ORDER[x.progress.state] - STATE_ORDER[y.progress.state] ||
      x.nickname.localeCompare(y.nickname, "id"),
  );

  return (
    <div className="flex flex-col gap-5">
      {back}
      <div className="flex flex-wrap items-start justify-between gap-x-6 gap-y-3">
        <div className="flex min-w-0 flex-col gap-1">
          <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">{a.title}</h1>
          <p className="m-0 text-[16px] font-semibold text-ink-muted">
            {a.topic} · {practiceTypeLabel(a.practiceType)} · {a.totalQuestions} soal
            {due === null ? "" : ` · ${due}`}
          </p>
        </div>
        {mode === "view" && (
          <div className="flex flex-wrap gap-1">
            <Button variant="secondary" onClick={() => setMode("edit")}>
              Ubah
            </Button>
            <Button variant="ghost" onClick={() => setMode("confirm-delete")}>
              Hapus
            </Button>
          </div>
        )}
      </div>
      {mode === "confirm-delete" && (
        <Card
          as="section"
          tone="warm"
          className="flex flex-col gap-3"
          aria-labelledby="hapus-tugas"
        >
          <h2 id="hapus-tugas" className="m-0 font-display text-[20px] font-semibold">
            Hapus tugas ini?
          </h2>
          <p className="m-0 text-[16px] font-semibold">
            Tugas hilang dari Beranda siswa.
            {started
              ? " Latihan yang sudah dikerjakan siswa tetap tersimpan di Progres mereka."
              : ""}
          </p>
          {deleteError !== null && <FormAlert tone="error">{deleteError}</FormAlert>}
          <div className="flex flex-wrap gap-2">
            <Button loading={deleting} loadingLabel="Menghapus…" onClick={() => void removeNow()}>
              Ya, hapus
            </Button>
            <Button variant="ghost" onClick={() => setMode("view")}>
              Batal
            </Button>
          </div>
        </Card>
      )}
      {mode === "edit" && (
        <div className="max-w-[560px]">
          <NewAssignmentPanel
            initial={a}
            locked={started}
            loadSubjects={loadSubjects}
            loadChapters={loadChapters}
            onSave={save}
            onCancel={() => setMode("view")}
            onSaved={(updated) => {
              setData((d) =>
                d.kind === "ready"
                  ? { kind: "ready", detail: { ...d.detail, assignment: updated } }
                  : d,
              );
              setMode("view");
            }}
          />
        </div>
      )}
      <dl className="m-0 flex flex-wrap gap-x-10 gap-y-3">
        <Stat label="Sudah mengerjakan" value={`${done.length}/${members.length}`} />
        <Stat label="Rata-rata benar" value={average === null ? "—" : `${average}%`} />
      </dl>
      <Card as="section" padded={false} className="overflow-hidden" aria-label="Siswa">
        {rows.length === 0 ? (
          <p className="m-0 px-5 py-10 text-center text-[16px] font-semibold text-ink-muted">
            Kelas ini belum punya siswa.
          </p>
        ) : (
          <ul className="m-0 list-none p-0">
            {rows.map((m) => (
              <li
                key={m.studentId}
                className="flex flex-wrap items-center gap-x-6 gap-y-1 border-b-2 border-line px-5 py-4 last:border-b-0"
              >
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="text-[16px] font-extrabold">{m.nickname}</span>
                  <span className="text-[14px] font-semibold text-ink-muted">{m.username}</span>
                </span>
                <span
                  className={cx(
                    "inline-flex items-center gap-2 text-[15px] font-extrabold whitespace-nowrap tabular-nums",
                    m.progress.state === "not_started" && "text-ink-muted",
                  )}
                >
                  <span
                    aria-hidden="true"
                    className={cx(
                      "size-2.5 rounded-full",
                      m.progress.state === "done"
                        ? "bg-success"
                        : m.progress.state === "started"
                          ? "bg-sun"
                          : "bg-line-strong",
                    )}
                  />
                  {progressText(m.progress)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}

function Stat({ label, value }: { readonly label: string; readonly value: string }) {
  return (
    <div className="flex flex-col">
      <dt className="text-[14px] font-extrabold text-ink-muted">{label}</dt>
      <dd className="m-0 font-display text-[28px] font-semibold tabular-nums">{value}</dd>
    </div>
  );
}
