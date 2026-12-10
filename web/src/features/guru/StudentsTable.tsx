import { useState } from "react";
import { cx } from "../../ui";
import {
  ATTENTION_LABEL,
  type Attention,
  attentionOf,
  type ClassMember,
  lastActiveText,
} from "./classes";

export type StudentsTableProps = {
  readonly members: readonly ClassMember[];
  readonly assignmentCount: number;
  readonly now: Date;
  /** The student whose action is running, so only that row shows it. */
  readonly busy: string | null;
  readonly onCode: (m: ClassMember) => void;
  readonly onRemove: (m: ClassMember) => void;
};

const ATTENTION_ORDER: Readonly<Record<Attention, number>> = {
  pending: 0,
  inactive: 1,
  struggling: 2,
};

/** Students who need a look come first, then everyone else by name. */
const ordered = (members: readonly ClassMember[], now: Date) =>
  members
    .map((m) => ({ m, attention: attentionOf(m, now) }))
    .sort((a, b) => {
      const ra = a.attention === null ? 9 : ATTENTION_ORDER[a.attention];
      const rb = b.attention === null ? 9 : ATTENTION_ORDER[b.attention];
      return ra - rb || a.m.nickname.localeCompare(b.m.nickname, "id");
    });

/** One row per student: when they last practised, how much, how well, and their assignments. */
export function StudentsTable({
  members,
  assignmentCount,
  now,
  busy,
  onCode,
  onRemove,
}: StudentsTableProps) {
  const [confirming, setConfirming] = useState<string | null>(null);
  if (members.length === 0) {
    return (
      <p className="m-0 px-5 py-10 text-center text-[16px] font-semibold text-ink-muted">
        Belum ada siswa. Bagikan kode kelas, atau buatkan akun untuk siswa yang belum punya.
      </p>
    );
  }
  return (
    <table className="w-full border-collapse text-left text-[15px]">
      <thead className="border-b-2 border-line text-[14px] font-extrabold text-ink-muted max-md:sr-only">
        <tr>
          <th scope="col" className="px-3 py-3">
            Siswa
          </th>
          <th scope="col" className="px-3 py-3">
            Aktif terakhir
          </th>
          <th scope="col" className="px-3 py-3 text-right">
            Latihan 7 hari
          </th>
          <th scope="col" className="px-3 py-3 text-right">
            Skor 30 hari
          </th>
          <th scope="col" className="px-3 py-3 text-right">
            Tugas
          </th>
          <th scope="col" className="px-3 py-3">
            <span className="sr-only">Tindakan</span>
          </th>
        </tr>
      </thead>
      <tbody>
        {ordered(members, now).map(({ m, attention }) => (
          <tr
            key={m.studentId}
            className="border-b-2 border-line last:border-b-0 max-md:grid max-md:grid-cols-3 max-md:gap-x-3 max-md:gap-y-2 max-md:px-4 max-md:py-4"
          >
            <th
              scope="row"
              className="px-4 py-3 align-top font-normal max-md:col-span-3 max-md:p-0"
            >
              <span className="block text-[16px] font-extrabold text-ink">{m.nickname}</span>
              <span className="block text-[14px] font-semibold text-ink-muted">{m.username}</span>
              {attention !== null && (
                <span
                  className={cx(
                    "mt-1 inline-flex items-center gap-1.5 text-[14px] font-extrabold whitespace-nowrap",
                    attention === "pending" ? "text-ink-muted" : "text-oops-ink",
                  )}
                >
                  <span
                    aria-hidden="true"
                    className={cx(
                      "size-2 rounded-full",
                      attention === "pending" ? "bg-ink-muted" : "bg-oops-solid",
                    )}
                  />
                  {ATTENTION_LABEL[attention]}
                </span>
              )}
            </th>
            <Cell label="Aktif terakhir">
              {m.pending ? "—" : lastActiveText(m.lastActiveAt, now)}
            </Cell>
            <Cell label="Latihan 7 hari" numeric>
              {String(m.practiceWeek)}
            </Cell>
            <Cell label="Skor 30 hari" numeric>
              {m.scoreMonth === null || m.scoreMonth === undefined ? "—" : String(m.scoreMonth)}
            </Cell>
            <Cell label="Tugas" numeric>
              {`${m.assignmentsDone}/${assignmentCount}`}
            </Cell>
            <td className="py-2 pr-4 pl-1 align-top max-md:col-span-3 max-md:p-0">
              {confirming === m.studentId ? (
                <span className="flex flex-wrap items-center justify-end gap-1 max-md:justify-start">
                  <span className="px-1 font-bold whitespace-nowrap">Keluarkan?</span>
                  <RowAction
                    tone="danger"
                    onClick={() => {
                      setConfirming(null);
                      onRemove(m);
                    }}
                  >
                    Ya, keluarkan
                  </RowAction>
                  <RowAction onClick={() => setConfirming(null)}>Batal</RowAction>
                </span>
              ) : (
                <span className="flex items-center justify-end gap-1 whitespace-nowrap max-md:justify-start">
                  <RowAction
                    busy={busy === m.studentId}
                    label={`${m.pending ? "Kode aktivasi" : "Kode atur ulang"} untuk ${m.nickname}`}
                    onClick={() => onCode(m)}
                  >
                    {busy === m.studentId ? "Membuat…" : m.pending ? "Kode aktivasi" : "Atur ulang"}
                  </RowAction>
                  <RowAction
                    label={`Keluarkan ${m.nickname} dari kelas`}
                    onClick={() => setConfirming(m.studentId)}
                  >
                    Keluarkan
                  </RowAction>
                </span>
              )}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Cell({
  label,
  numeric = false,
  children,
}: {
  readonly label: string;
  readonly numeric?: boolean;
  readonly children: string;
}) {
  return (
    <td
      className={cx(
        "px-3 py-3 align-top font-bold whitespace-nowrap max-md:p-0",
        numeric && "text-right tabular-nums max-md:text-left",
      )}
    >
      <span className="hidden text-[13px] font-extrabold text-ink-muted max-md:block">{label}</span>
      {children}
    </td>
  );
}

/** A row's action: small enough that two fit beside a student, still a 44px target. */
function RowAction({
  onClick,
  children,
  label,
  busy = false,
  tone = "plain",
}: {
  readonly onClick: () => void;
  readonly children: string;
  readonly label?: string;
  readonly busy?: boolean;
  readonly tone?: "plain" | "danger";
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={busy}
      aria-busy={busy || undefined}
      aria-label={label}
      className={cx(
        "min-h-11 cursor-pointer rounded-chip px-3 text-[15px] font-extrabold focus-visible:outline-3 focus-visible:outline-primary disabled:cursor-wait disabled:opacity-70",
        tone === "danger"
          ? "bg-oops-soft text-oops-ink hover:brightness-95"
          : "text-primary-ink hover:bg-primary-soft",
      )}
    >
      {children}
    </button>
  );
}
