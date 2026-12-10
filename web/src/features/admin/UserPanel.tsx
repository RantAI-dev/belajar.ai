import { type FormEvent, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, FormAlert, SelectField, TextField } from "../../ui";
import { type Grade, isGrade } from "../auth";
import { GRADE_OPTIONS } from "./CreateUserPanel";
import {
  type AccountStatus,
  type AdminUser,
  assignableRoles,
  canChangeRoleOrStatus,
  canManage,
  formatWhen,
  type IssuedCode,
  isRole,
  ROLE_LABEL,
  type Role,
  STATUS_LABEL,
} from "./rules";

export type UserChanges = {
  readonly nickname?: string;
  readonly grade?: Grade;
  readonly email?: string;
  readonly role?: Role;
  readonly status?: Exclude<AccountStatus, "pending_setup">;
};

export type UserPanelProps = {
  readonly user: AdminUser;
  readonly actorId: string;
  readonly actorRole: Role;
  readonly onSave: (changes: UserChanges) => Promise<Result<AdminUser, FormMessage>>;
  readonly onIssueCode: () => Promise<Result<IssuedCode, FormMessage>>;
  readonly onCodeIssued: (issued: IssuedCode) => void;
  readonly onClose: () => void;
};

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/** One account: its details, its role and state, and a fresh code when its owner is locked out. */
export function UserPanel({
  user,
  actorId,
  actorRole,
  onSave,
  onIssueCode,
  onCodeIssued,
  onClose,
}: UserPanelProps) {
  const manageable = canManage(actorRole, user.role);
  const roleAndStatus = canChangeRoleOrStatus(actorRole, actorId, user);
  const [nickname, setNickname] = useState(user.nickname);
  const [grade, setGrade] = useState<Grade>(isGrade(user.grade) ? user.grade : 7);
  const [email, setEmail] = useState(user.email ?? "");
  const [role, setRole] = useState<Role>(user.role);
  const [busy, setBusy] = useState<"save" | "status" | "code" | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [emailError, setEmailError] = useState<string | undefined>(undefined);

  const run = async <T,>(
    kind: "save" | "status" | "code",
    action: () => Promise<Result<T, FormMessage>>,
    done: (value: T) => void,
  ) => {
    if (busy !== null) return;
    setBusy(kind);
    setNotice(null);
    setProblem(null);
    const r = await action();
    setBusy(null);
    if (r.ok) done(r.value);
    else setProblem(r.error.form ?? Object.values(r.error.fields)[0] ?? null);
  };

  const save = (e: FormEvent) => {
    e.preventDefault();
    const trimmed = email.trim();
    if (trimmed.length > 0 && !EMAIL.test(trimmed)) {
      setEmailError("Alamat email belum lengkap.");
      return;
    }
    setEmailError(undefined);
    const changes: UserChanges = {
      ...(nickname.trim() !== user.nickname ? { nickname: nickname.trim() } : {}),
      ...(grade !== user.grade ? { grade } : {}),
      ...(trimmed !== (user.email ?? "") ? { email: trimmed } : {}),
      ...(role !== user.role ? { role } : {}),
    };
    if (Object.keys(changes).length === 0) {
      setNotice("Belum ada yang berubah.");
      return;
    }
    void run(
      "save",
      () => onSave(changes),
      () => setNotice("Tersimpan."),
    );
  };

  const toggleStatus = () => {
    const status = user.status === "disabled" ? "active" : "disabled";
    void run(
      "status",
      () => onSave({ status }),
      () =>
        setNotice(
          status === "disabled"
            ? "Akun dinonaktifkan. Semua sesinya sudah diputus."
            : "Akun aktif lagi.",
        ),
    );
  };

  const pending = user.status === "pending_setup";

  return (
    <Card as="section" aria-labelledby="kelola-title" className="flex flex-col gap-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-1">
          <h2
            id="kelola-title"
            className="m-0 font-display text-[22px] leading-tight font-semibold"
          >
            {user.nickname}
          </h2>
          <span className="text-[15px] font-bold break-all text-ink-muted">
            @{user.username} · {ROLE_LABEL[user.role]} · {STATUS_LABEL[user.status]}
          </span>
          <span className="text-[14px] font-semibold text-ink-muted">
            Dibuat {formatWhen(user.createdAt)}
          </span>
        </div>
        <Button variant="ghost" onClick={onClose}>
          Tutup
        </Button>
      </div>

      {notice !== null && <FormAlert tone="success">{notice}</FormAlert>}
      {problem !== null && <FormAlert tone="error">{problem}</FormAlert>}

      {!manageable ? (
        <p className="m-0 text-[16px] font-semibold text-ink-muted">
          Akun {ROLE_LABEL[user.role].toLowerCase()} hanya bisa diubah oleh superadmin.
        </p>
      ) : (
        <>
          <form onSubmit={save} className="flex flex-col gap-4" noValidate>
            <TextField
              label="Nama panggilan"
              value={nickname}
              onValueChange={setNickname}
              maxLength={40}
            />
            <SelectField
              label="Kelas"
              value={String(grade)}
              options={GRADE_OPTIONS}
              onValueChange={(v) => {
                const n = Number(v);
                if (isGrade(n)) setGrade(n);
              }}
            />
            <TextField
              label="Email"
              type="email"
              value={email}
              onValueChange={setEmail}
              spellCheck={false}
              hint="Kosongkan untuk menghapus email."
              {...(emailError !== undefined ? { error: emailError } : {})}
            />
            <SelectField
              label="Peran"
              value={role}
              disabled={!roleAndStatus}
              options={assignableRoles(actorRole).map((r) => ({ value: r, label: ROLE_LABEL[r] }))}
              onValueChange={(v) => {
                if (isRole(v)) setRole(v);
              }}
              {...(!roleAndStatus && actorId === user.id
                ? { hint: "Peran akunmu sendiri diubah oleh superadmin lain." }
                : {})}
            />
            <Button
              type="submit"
              className="self-start"
              loading={busy === "save"}
              loadingLabel="Menyimpan…"
            >
              Simpan perubahan
            </Button>
          </form>

          <div className="flex flex-col gap-3 border-t-2 border-line pt-4">
            <h3 className="m-0 text-[17px] font-extrabold">
              {pending ? "Kode aktivasi" : "Lupa kata sandi?"}
            </h3>
            <p className="m-0 text-[15px] font-semibold text-ink-muted">
              {pending
                ? "Kode lama hilang atau kedaluwarsa? Buat yang baru; kode lama langsung tidak berlaku."
                : "Buat kode atur ulang (berlaku 24 jam). Pemiliknya memasukkan kode di halaman Aktifkan akun."}
            </p>
            <Button
              variant="secondary"
              className="self-start"
              disabled={user.status === "disabled"}
              loading={busy === "code"}
              loadingLabel="Membuat kode…"
              onClick={() => void run("code", onIssueCode, onCodeIssued)}
            >
              {pending ? "Buat kode aktivasi baru" : "Buat kode atur ulang"}
            </Button>
            {user.status === "disabled" && (
              <span className="text-[14px] font-semibold text-ink-muted">
                Aktifkan akunnya dulu sebelum membuat kode.
              </span>
            )}
          </div>

          {roleAndStatus && !pending && (
            <div className="flex flex-col gap-3 border-t-2 border-line pt-4">
              <h3 className="m-0 text-[17px] font-extrabold">
                {user.status === "disabled" ? "Akun nonaktif" : "Nonaktifkan akun"}
              </h3>
              <p className="m-0 text-[15px] font-semibold text-ink-muted">
                {user.status === "disabled"
                  ? "Pemilik akun tidak bisa masuk sampai akun ini diaktifkan lagi."
                  : "Pemilik akun langsung keluar dari semua perangkat dan tidak bisa masuk lagi. Riwayat belajarnya tetap tersimpan."}
              </p>
              <Button
                variant={user.status === "disabled" ? "secondary" : "ghost"}
                className={
                  user.status === "disabled"
                    ? "self-start"
                    : "self-start text-oops-ink hover:bg-oops-soft"
                }
                loading={busy === "status"}
                loadingLabel="Menyimpan…"
                onClick={toggleStatus}
              >
                {user.status === "disabled" ? "Aktifkan lagi" : "Nonaktifkan"}
              </Button>
            </div>
          )}
        </>
      )}
    </Card>
  );
}
