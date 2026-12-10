import { type FormEvent, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, FormAlert, SelectField, TextField } from "../../ui";
import { type Grade, gradeLabel, isGrade } from "../auth";
import { assignableRoles, type IssuedCode, isRole, ROLE_LABEL, type Role } from "./rules";

export type NewAccount = {
  readonly role: Role;
  readonly nickname: string;
  readonly username: string;
  readonly grade: Grade;
  readonly email: string | null;
};

export type CreateUserPanelProps = {
  readonly actorRole: Role;
  readonly onCreate: (account: NewAccount) => Promise<Result<IssuedCode, FormMessage>>;
  readonly onCreated: (issued: IssuedCode) => void;
  readonly onCancel: () => void;
};

export const GRADE_OPTIONS = Array.from({ length: 12 }, (_, i) => i + 1)
  .filter(isGrade)
  .map((g) => ({ value: String(g), label: gradeLabel(g) }));

const USERNAME = /^[A-Za-z0-9_.]{3,32}$/;
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

type Errors = Partial<Record<"nickname" | "username" | "email", string>>;

const check = (v: { nickname: string; username: string; email: string; role: Role }): Errors => ({
  ...(v.nickname.length === 0 ? { nickname: "Tulis nama panggilannya." } : {}),
  ...(USERNAME.test(v.username)
    ? {}
    : { username: "3–32 huruf, angka, titik atau garis bawah, tanpa spasi." }),
  ...(v.email.length > 0 && !EMAIL.test(v.email)
    ? { email: "Alamat email belum lengkap." }
    : v.email.length === 0 && v.role !== "student"
      ? { email: "Guru dan admin perlu email, untuk atur ulang kata sandi nanti." }
      : {}),
});

const errorProp = (message: string | undefined) =>
  message === undefined ? {} : { error: message };

/** A new account starts waiting for activation: its owner sets the password with the code. */
export function CreateUserPanel({
  actorRole,
  onCreate,
  onCreated,
  onCancel,
}: CreateUserPanelProps) {
  const roles = assignableRoles(actorRole);
  const [role, setRole] = useState<Role>("student");
  const [nickname, setNickname] = useState("");
  const [username, setUsername] = useState("");
  const [grade, setGrade] = useState<Grade>(7);
  const [email, setEmail] = useState("");
  const [errors, setErrors] = useState<Errors>({});
  const [problem, setProblem] = useState<FormMessage | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    const values = {
      nickname: nickname.trim(),
      username: username.trim(),
      email: email.trim(),
      role,
    };
    const found = check(values);
    setErrors(found);
    if (Object.keys(found).length > 0) return;
    setBusy(true);
    const r = await onCreate({
      ...values,
      grade,
      email: values.email.length > 0 ? values.email : null,
    });
    setBusy(false);
    if (r.ok) onCreated(r.value);
    else setProblem(r.error);
  };

  const shown: Errors = {
    ...(problem?.fields.nickname !== undefined ? { nickname: problem.fields.nickname } : {}),
    ...(problem?.fields.username !== undefined ? { username: problem.fields.username } : {}),
    ...(problem?.fields.email !== undefined ? { email: problem.fields.email } : {}),
    ...errors,
  };

  return (
    <Card
      as="form"
      onSubmit={submit}
      aria-labelledby="tambah-title"
      className="flex flex-col gap-4"
    >
      <div className="flex flex-col gap-1">
        <h2 id="tambah-title" className="m-0 font-display text-[22px] font-semibold">
          Tambah pengguna
        </h2>
        <p className="m-0 text-[15px] font-semibold text-ink-muted">
          Setelah dibuat, kamu dapat kode aktivasi. Pemilik akun memakainya untuk membuat kata sandi
          sendiri.
        </p>
      </div>
      {problem?.form !== undefined && problem.form !== null && (
        <FormAlert tone="error">{problem.form}</FormAlert>
      )}
      <div className="grid gap-4 md:grid-cols-2">
        <SelectField
          label="Peran"
          value={role}
          options={roles.map((r) => ({ value: r, label: ROLE_LABEL[r] }))}
          onValueChange={(v) => {
            if (isRole(v)) setRole(v);
          }}
        />
        <SelectField
          label="Kelas"
          {...(role === "student" ? {} : { hint: "Kelas yang dibuka saat akun ini belajar." })}
          value={String(grade)}
          options={GRADE_OPTIONS}
          onValueChange={(v) => {
            const n = Number(v);
            if (isGrade(n)) setGrade(n);
          }}
        />
        <TextField
          label="Nama panggilan"
          value={nickname}
          onValueChange={setNickname}
          maxLength={40}
          autoComplete="off"
          {...errorProp(shown.nickname)}
        />
        <TextField
          label="Nama pengguna"
          hint="Untuk masuk. Tertulis di kartu akun."
          value={username}
          onValueChange={setUsername}
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          {...errorProp(shown.username)}
        />
        <TextField
          label={role === "student" ? "Email (boleh kosong)" : "Email"}
          type="email"
          value={email}
          onValueChange={setEmail}
          autoComplete="off"
          spellCheck={false}
          className="md:col-span-2"
          {...errorProp(shown.email)}
        />
      </div>
      <div className="flex flex-wrap gap-3">
        <Button type="submit" loading={busy} loadingLabel="Membuat…">
          Buat akun
        </Button>
        <Button variant="ghost" onClick={onCancel}>
          Batal
        </Button>
      </div>
    </Card>
  );
}
