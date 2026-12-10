import { useCallback, useEffect, useRef, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, cx, ErrorState, SelectField, TextField } from "../../ui";
import { gradeLabel, isGrade } from "../auth";
import { CodeSlip } from "./CodeSlip";
import { CreateUserPanel, type NewAccount } from "./CreateUserPanel";
import {
  type AccountStatus,
  type AdminUser,
  assignableRoles,
  formatWhen,
  type IssuedCode,
  isRole,
  isStatus,
  ROLE_LABEL,
  ROLES,
  type Role,
  STATUS_LABEL,
  STATUSES,
} from "./rules";
import { type UserChanges, UserPanel } from "./UserPanel";

export type UserQuery = {
  readonly q: string;
  readonly role: Role | null;
  readonly status: AccountStatus | null;
  readonly cursor: string | null;
};

export type UserPage = { readonly data: readonly AdminUser[]; readonly nextCursor: string | null };

export type UsersScreenProps = {
  readonly actorId: string;
  readonly actorRole: Role;
  /** Where a code's owner goes: the activation page, with `?u=` added per account. */
  readonly activateBase: string;
  readonly load: (query: UserQuery) => Promise<Result<UserPage, string>>;
  readonly create: (account: NewAccount) => Promise<Result<IssuedCode, FormMessage>>;
  readonly save: (id: string, changes: UserChanges) => Promise<Result<AdminUser, FormMessage>>;
  readonly issueCode: (user: AdminUser) => Promise<Result<IssuedCode, FormMessage>>;
};

type List =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "ready"; readonly users: readonly AdminUser[]; readonly next: string | null };

const STATUS_TONE: Readonly<Record<AccountStatus, string>> = {
  active: "bg-success",
  pending_setup: "bg-sun-edge",
  disabled: "bg-ink-faint",
};

function StatusText({ status }: { readonly status: AccountStatus }) {
  return (
    <span className="inline-flex items-center gap-2 whitespace-nowrap">
      <span aria-hidden="true" className={cx("size-2.5 rounded-full", STATUS_TONE[status])} />
      {STATUS_LABEL[status]}
    </span>
  );
}

const gradeText = (grade: number): string =>
  isGrade(grade) ? gradeLabel(grade) : `Kelas ${grade}`;

/** Every account, searchable, with the ones this admin may change one click away. */
export function UsersScreen({
  actorId,
  actorRole,
  activateBase,
  load,
  create,
  save,
  issueCode,
}: UsersScreenProps) {
  const [q, setQ] = useState("");
  const [role, setRole] = useState<Role | null>(null);
  const [status, setStatus] = useState<AccountStatus | null>(null);
  const [list, setList] = useState<List>({ kind: "loading" });
  const [more, setMore] = useState<"idle" | "loading" | "failed">("idle");
  const [selected, setSelected] = useState<AdminUser | null>(null);
  const [adding, setAdding] = useState(false);
  const [slip, setSlip] = useState<IssuedCode | null>(null);
  const request = useRef(0);

  const fetchFirst = useCallback(
    async (query: Omit<UserQuery, "cursor">) => {
      const mine = ++request.current;
      setList({ kind: "loading" });
      const r = await load({ ...query, cursor: null });
      // A slower answer to an older search never replaces a newer one.
      if (mine !== request.current) return;
      setList(
        r.ok
          ? { kind: "ready", users: r.value.data, next: r.value.nextCursor }
          : { kind: "failed", message: r.error },
      );
    },
    [load],
  );

  useEffect(() => {
    const t = window.setTimeout(
      () => void fetchFirst({ q: q.trim(), role, status }),
      q.length > 0 ? 250 : 0,
    );
    return () => window.clearTimeout(t);
  }, [fetchFirst, q, role, status]);

  const loadMore = async () => {
    if (list.kind !== "ready" || list.next === null) return;
    setMore("loading");
    const r = await load({ q: q.trim(), role, status, cursor: list.next });
    if (!r.ok) {
      setMore("failed");
      return;
    }
    setMore("idle");
    setList({ kind: "ready", users: [...list.users, ...r.value.data], next: r.value.nextCursor });
  };

  const replace = (user: AdminUser) => {
    setSelected(user);
    setList((l) =>
      l.kind === "ready" ? { ...l, users: l.users.map((u) => (u.id === user.id ? user : u)) } : l,
    );
  };

  const slipUrl = (username: string) => `${activateBase}?u=${encodeURIComponent(username)}`;
  const canAdd = assignableRoles(actorRole).length > 0;

  const side =
    slip !== null ? (
      <CodeSlip issued={slip} activateUrl={slipUrl(slip.username)} onDone={() => setSlip(null)} />
    ) : adding ? (
      <CreateUserPanel
        actorRole={actorRole}
        onCreate={create}
        onCancel={() => setAdding(false)}
        onCreated={(issued) => {
          setAdding(false);
          setSlip(issued);
          void fetchFirst({ q: q.trim(), role, status });
        }}
      />
    ) : selected !== null ? (
      <UserPanel
        key={selected.id}
        user={selected}
        actorId={actorId}
        actorRole={actorRole}
        onClose={() => setSelected(null)}
        onSave={async (changes) => {
          const r = await save(selected.id, changes);
          if (r.ok) replace(r.value);
          return r;
        }}
        onIssueCode={() => issueCode(selected)}
        onCodeIssued={setSlip}
      />
    ) : null;

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">Pengguna</h1>
          <p className="m-0 text-[16px] font-semibold text-ink-muted">
            Siswa, guru dan admin di satu tempat. Klik nama untuk mengelola akunnya.
          </p>
        </div>
        {canAdd && (
          <Button
            onClick={() => {
              setSelected(null);
              setSlip(null);
              setAdding(true);
            }}
          >
            Tambah pengguna
          </Button>
        )}
      </div>

      <search className="grid gap-3 md:grid-cols-[minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)]">
        <TextField
          label="Cari"
          type="search"
          placeholder="Nama, nama pengguna atau email"
          value={q}
          onValueChange={setQ}
          autoComplete="off"
          spellCheck={false}
        />
        <SelectField
          label="Peran"
          value={role ?? ""}
          options={[
            { value: "", label: "Semua peran" },
            ...ROLES.map((r) => ({ value: r, label: ROLE_LABEL[r] })),
          ]}
          onValueChange={(v) => setRole(isRole(v) ? v : null)}
        />
        <SelectField
          label="Status"
          value={status ?? ""}
          options={[
            { value: "", label: "Semua status" },
            ...STATUSES.map((s) => ({ value: s, label: STATUS_LABEL[s] })),
          ]}
          onValueChange={(v) => setStatus(isStatus(v) ? v : null)}
        />
      </search>

      <div
        className={cx(
          "grid items-start gap-5",
          side !== null && "lg:grid-cols-[minmax(0,1fr)_420px]",
        )}
      >
        {side !== null && <div className="lg:sticky lg:top-6 lg:order-2">{side}</div>}
        <Card padded={false} className="overflow-hidden lg:order-1">
          {list.kind === "failed" ? (
            <ErrorState
              message={list.message}
              onRetry={() => void fetchFirst({ q: q.trim(), role, status })}
            />
          ) : (
            <table className="w-full border-collapse text-left text-[15px]">
              <caption className="sr-only">Daftar pengguna</caption>
              <thead className="max-md:sr-only">
                <tr className="border-b-2 border-line text-[14px] font-extrabold text-ink-muted">
                  <th scope="col" className="px-4 py-3">
                    Nama
                  </th>
                  <th scope="col" className="px-4 py-3">
                    Peran
                  </th>
                  <th scope="col" className="px-4 py-3">
                    Status
                  </th>
                  <th scope="col" className="px-4 py-3 max-xl:hidden">
                    Kelas
                  </th>
                  <th scope="col" className="px-4 py-3 max-xl:hidden">
                    Dibuat
                  </th>
                </tr>
              </thead>
              <tbody aria-busy={list.kind === "loading"}>
                {list.kind === "loading" &&
                  [0, 1, 2, 3, 4].map((i) => (
                    <tr key={i} className="border-b-2 border-line last:border-b-0">
                      <td colSpan={5} className="px-4 py-4">
                        <div className="h-5 w-2/3 animate-pulse rounded-chip bg-surface-alt motion-reduce:animate-none" />
                      </td>
                    </tr>
                  ))}
                {list.kind === "ready" && list.users.length === 0 && (
                  <tr>
                    <td
                      colSpan={5}
                      className="px-4 py-10 text-center text-[16px] font-semibold text-ink-muted"
                    >
                      {q.length > 0 || role !== null || status !== null
                        ? "Tidak ada akun yang cocok. Ubah pencarian atau saringannya."
                        : "Belum ada akun. Tambah pengguna pertama dengan tombol di atas."}
                    </td>
                  </tr>
                )}
                {list.kind === "ready" &&
                  list.users.map((u) => (
                    <tr
                      key={u.id}
                      className={cx(
                        "border-b-2 border-line last:border-b-0 max-md:flex max-md:flex-wrap max-md:gap-x-3 max-md:px-4 max-md:py-3",
                        selected?.id === u.id && "bg-primary-soft",
                      )}
                    >
                      <th scope="row" className="px-4 py-3 font-normal max-md:w-full max-md:p-0">
                        <button
                          type="button"
                          onClick={() => {
                            setAdding(false);
                            setSlip(null);
                            setSelected(u);
                          }}
                          className="flex min-h-11 cursor-pointer flex-col items-start justify-center rounded-[10px] text-left hover:text-primary-ink"
                        >
                          <span className="text-[16px] font-extrabold">{u.nickname}</span>
                          <span className="text-[14px] font-semibold break-all text-ink-muted">
                            @{u.username}
                            {u.email ? ` · ${u.email}` : ""}
                          </span>
                        </button>
                      </th>
                      <td className="px-4 py-3 font-bold max-md:p-0">{ROLE_LABEL[u.role]}</td>
                      <td className="px-4 py-3 font-bold max-md:p-0">
                        <StatusText status={u.status} />
                      </td>
                      <td className="px-4 py-3 font-semibold whitespace-nowrap text-ink-muted max-xl:hidden">
                        {gradeText(u.grade)}
                      </td>
                      <td className="px-4 py-3 font-semibold whitespace-nowrap text-ink-muted tabular-nums max-xl:hidden">
                        {formatWhen(u.createdAt)}
                      </td>
                    </tr>
                  ))}
              </tbody>
            </table>
          )}
          {list.kind === "ready" && list.next !== null && (
            <div className="flex flex-wrap items-center gap-3 border-t-2 border-line px-4 py-3">
              <Button
                variant="ghost"
                loading={more === "loading"}
                loadingLabel="Memuat…"
                onClick={() => void loadMore()}
              >
                Muat lebih banyak
              </Button>
              {more === "failed" && (
                <span role="alert" className="text-[15px] font-bold text-oops-ink">
                  Gagal memuat. Coba lagi.
                </span>
              )}
            </div>
          )}
        </Card>
      </div>
    </div>
  );
}
