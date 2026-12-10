import { useCallback, useEffect, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import {
  AppLink,
  ArrowLeftIcon,
  Button,
  Card,
  ErrorState,
  FormAlert,
  LoadingState,
} from "../../ui";
import { CodeSlip, type IssuedCode } from "../admin";
import { AddStudentPanel, type NewStudent } from "./AddStudentPanel";
import {
  type AddedStudent,
  type Assignment,
  type Chapter,
  type Class,
  type ClassDetail,
  type ClassMember,
  doneShare,
  dueText,
  practiceTypeLabel,
  type Subject,
} from "./classes";
import { type NewAssignment, NewAssignmentPanel } from "./NewAssignmentPanel";
import { StudentsTable } from "./StudentsTable";

export type ClassScreenProps = {
  readonly load: () => Promise<Result<ClassDetail, string>>;
  readonly newJoinCode: () => Promise<Result<Class, string>>;
  readonly addStudent: (s: NewStudent) => Promise<Result<AddedStudent, FormMessage>>;
  readonly issueCode: (m: ClassMember) => Promise<Result<IssuedCode, string>>;
  readonly removeStudent: (m: ClassMember) => Promise<Result<null, string>>;
  readonly loadSubjects: () => Promise<Result<readonly Subject[], string>>;
  readonly loadChapters: (subjectId: string) => Promise<Result<readonly Chapter[], string>>;
  readonly createAssignment: (a: NewAssignment) => Promise<Result<Assignment, FormMessage>>;
  readonly assignmentHref: (id: string) => string;
  /** The activation page with the username filled in. */
  readonly activateUrl: (username: string) => string;
  readonly backHref: string;
};

type Data =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "ready"; readonly detail: ClassDetail };

/** What the side column holds: the add-student form, a code to hand over, or a new assignment. */
type Side =
  | { readonly kind: "add" }
  | { readonly kind: "slip"; readonly issued: IssuedCode }
  | { readonly kind: "assign" };

/** One class: its code, its students and how they are doing, and what was assigned to them. */
export function ClassScreen(props: ClassScreenProps) {
  const { load, backHref } = props;
  const [data, setData] = useState<Data>({ kind: "loading" });
  const [side, setSide] = useState<Side>({ kind: "add" });
  const [busy, setBusy] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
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
      Kelasku
    </AppLink>
  );

  if (data.kind !== "ready") {
    return (
      <div className="flex flex-col gap-5">
        {back}
        {data.kind === "loading" ? (
          <LoadingState text="Memuat kelas…" />
        ) : (
          <Card>
            <ErrorState message={data.message} onRetry={() => void refresh()} />
          </Card>
        )}
      </div>
    );
  }

  const { class: klass, members, assignments } = data.detail;
  const update = (f: (d: ClassDetail) => ClassDetail) =>
    setData((d) => (d.kind === "ready" ? { kind: "ready", detail: f(d.detail) } : d));

  const issue = async (m: ClassMember) => {
    setBusy(m.studentId);
    setActionError(null);
    const r = await props.issueCode(m);
    setBusy(null);
    if (!r.ok) return setActionError(r.error);
    setSide({ kind: "slip", issued: r.value });
  };

  const remove = async (m: ClassMember) => {
    setBusy(m.studentId);
    setActionError(null);
    const r = await props.removeStudent(m);
    setBusy(null);
    if (!r.ok) return setActionError(r.error);
    update((d) => ({
      ...d,
      class: { ...d.class, memberCount: d.class.memberCount - 1 },
      members: d.members.filter((x) => x.studentId !== m.studentId),
    }));
  };

  return (
    <div className="flex flex-col gap-5">
      {back}
      <div className="flex flex-wrap items-end justify-between gap-x-8 gap-y-3">
        <div className="flex flex-col gap-1">
          <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">{klass.name}</h1>
          <p className="m-0 text-[16px] font-semibold text-ink-muted">
            Kelas {klass.grade} · {klass.memberCount} siswa
          </p>
        </div>
        <JoinCode
          code={klass.joinCode}
          renew={props.newJoinCode}
          onRenewed={(c) => update((d) => ({ ...d, class: c }))}
        />
      </div>
      {actionError !== null && <FormAlert tone="error">{actionError}</FormAlert>}
      <div className="grid items-start gap-5 lg:grid-cols-[minmax(0,1fr)_380px]">
        <div className="flex min-w-0 flex-col gap-5">
          <Card
            as="section"
            padded={false}
            className="overflow-hidden"
            aria-labelledby="tugas-kelas"
          >
            <div className="flex flex-wrap items-center justify-between gap-3 border-b-2 border-line px-5 py-4">
              <h2 id="tugas-kelas" className="m-0 font-display text-[22px] font-semibold">
                Tugas
              </h2>
              {side.kind !== "assign" && (
                <Button variant="secondary" onClick={() => setSide({ kind: "assign" })}>
                  Beri tugas
                </Button>
              )}
            </div>
            <AssignmentList
              assignments={assignments}
              members={members.length}
              now={now}
              href={props.assignmentHref}
            />
          </Card>
          <Card
            as="section"
            padded={false}
            className="overflow-hidden"
            aria-labelledby="siswa-kelas"
          >
            <h2
              id="siswa-kelas"
              className="m-0 border-b-2 border-line px-5 py-4 font-display text-[22px] font-semibold"
            >
              Siswa
            </h2>
            <StudentsTable
              members={members}
              assignmentCount={assignments.length}
              now={now}
              busy={busy}
              onCode={(m) => void issue(m)}
              onRemove={(m) => void remove(m)}
            />
          </Card>
        </div>
        <div className="lg:sticky lg:top-6">
          {side.kind === "slip" ? (
            <CodeSlip
              issued={side.issued}
              activateUrl={props.activateUrl(side.issued.username)}
              onDone={() => setSide({ kind: "add" })}
            />
          ) : side.kind === "assign" ? (
            <NewAssignmentPanel
              loadSubjects={props.loadSubjects}
              loadChapters={props.loadChapters}
              onCreate={props.createAssignment}
              onCancel={() => setSide({ kind: "add" })}
              onCreated={(a) => {
                update((d) => ({ ...d, assignments: [a, ...d.assignments] }));
                setSide({ kind: "add" });
              }}
            />
          ) : (
            <AddStudentPanel
              joinCode={klass.joinCode}
              onAdd={props.addStudent}
              onAdded={(added) => {
                update((d) => ({
                  ...d,
                  class: { ...d.class, memberCount: d.class.memberCount + 1 },
                  members: [...d.members, added.member],
                }));
                setSide({
                  kind: "slip",
                  issued: {
                    username: added.member.username,
                    code: added.code,
                    expiresAt: added.expiresAt,
                    purpose: "activate",
                  },
                });
              }}
            />
          )}
        </div>
      </div>
    </div>
  );
}

function JoinCode({
  code,
  renew,
  onRenewed,
}: {
  readonly code: string;
  readonly renew: ClassScreenProps["newJoinCode"];
  readonly onRenewed: (c: Class) => void;
}) {
  const [copied, setCopied] = useState<"idle" | "done" | "failed">("idle");
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied("done");
    } catch {
      setCopied("failed");
    }
  };

  const replace = async () => {
    setBusy(true);
    setError(null);
    const r = await renew();
    setBusy(false);
    setConfirming(false);
    if (!r.ok) return setError(r.error);
    setCopied("idle");
    onRenewed(r.value);
  };

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <span className="flex flex-col">
          <span className="text-[14px] font-extrabold text-ink-muted">Kode kelas</span>
          <span className="font-mono text-[26px] leading-tight font-bold tracking-[0.06em] text-ink">
            {code}
          </span>
        </span>
        <span className="flex flex-wrap gap-1">
          <Button variant="secondary" onClick={() => void copy()}>
            {copied === "done" ? "Tersalin" : "Salin"}
          </Button>
          {!confirming && (
            <Button variant="ghost" onClick={() => setConfirming(true)}>
              Kode baru
            </Button>
          )}
        </span>
      </div>
      <p aria-live="polite" className="m-0 text-[14px] font-semibold text-ink-muted empty:hidden">
        {copied === "failed"
          ? "Tidak bisa menyalin otomatis. Pilih kodenya lalu salin manual."
          : ""}
      </p>
      {confirming && (
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[15px] font-bold">Kode lama berhenti berlaku. Lanjut?</span>
          <Button loading={busy} loadingLabel="Membuat…" onClick={() => void replace()}>
            Ya, ganti
          </Button>
          <Button variant="ghost" onClick={() => setConfirming(false)}>
            Batal
          </Button>
        </div>
      )}
      {error !== null && <FormAlert tone="error">{error}</FormAlert>}
    </div>
  );
}

function AssignmentList({
  assignments,
  members,
  now,
  href,
}: {
  readonly assignments: readonly Assignment[];
  readonly members: number;
  readonly now: Date;
  readonly href: (id: string) => string;
}) {
  if (assignments.length === 0) {
    return (
      <p className="m-0 px-5 py-8 text-center text-[16px] font-semibold text-ink-muted">
        Belum ada tugas. Tugas muncul di Beranda setiap siswa kelas ini.
      </p>
    );
  }
  return (
    <ul className="m-0 list-none p-0">
      {assignments.map((a) => {
        const due = dueText(a.dueAt, now);
        return (
          <li key={a.id} className="border-b-2 border-line last:border-b-0">
            <AppLink
              href={href(a.id)}
              className="flex flex-col gap-1 px-5 py-4 hover:bg-surface-alt focus-visible:outline-3 focus-visible:outline-offset-[-3px] focus-visible:outline-primary sm:flex-row sm:items-center sm:gap-6"
            >
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="text-[17px] font-extrabold text-ink">{a.title}</span>
                <span className="text-[15px] font-semibold text-ink-muted">
                  {practiceTypeLabel(a.practiceType)} · {a.totalQuestions} soal
                  {due === null ? "" : ` · ${due}`}
                </span>
              </span>
              <span className="text-[15px] font-bold whitespace-nowrap tabular-nums">
                {doneShare(a, members)}
              </span>
            </AppLink>
          </li>
        );
      })}
    </ul>
  );
}
