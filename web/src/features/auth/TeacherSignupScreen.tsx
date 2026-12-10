import { type FormEvent, useState } from "react";
import { AppLink, Button, FormAlert, PasswordField, TextField } from "../../ui";
import { AuthFrame } from "./AuthFrame";
import {
  noErrors,
  normalizeCode,
  type TeacherSignupErrors,
  validateTeacherSignup,
} from "./accountForms";
import { GradePicker } from "./GradePicker";
import type { Grade } from "./grades";
import { PASSWORD_MIN } from "./validate";

export type TeacherSignupSubmit = {
  readonly code: string;
  readonly nickname: string;
  readonly username: string;
  readonly email: string | null;
  readonly grade: Grade;
  readonly password: string;
};

export type TeacherSignupScreenProps = {
  readonly onSubmit: (values: TeacherSignupSubmit) => void;
  readonly loginHref: string;
  readonly initialCode?: string;
  readonly submitting?: boolean;
  readonly error?: string;
  /** Errors the server sent back, by field (e.g. the username is taken). */
  readonly serverErrors?: TeacherSignupErrors;
};

const errorProp = (message: string | undefined) =>
  message === undefined ? {} : { error: message };

/** A teacher with an admin's invitation code makes their own account. */
export function TeacherSignupScreen({
  onSubmit,
  loginHref,
  initialCode = "",
  submitting = false,
  error,
  serverErrors = {},
}: TeacherSignupScreenProps) {
  const [code, setCode] = useState(initialCode);
  const [nickname, setNickname] = useState("");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [grade, setGrade] = useState<Grade | null>(null);
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [errors, setErrors] = useState<TeacherSignupErrors>({});
  const shown: TeacherSignupErrors = { ...serverErrors, ...errors };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const found = validateTeacherSignup(
      { code, nickname, username, email, password, confirm },
      grade,
    );
    setErrors(found);
    if (!noErrors(found) || grade === null) return;
    onSubmit({
      code: normalizeCode(code),
      nickname: nickname.trim(),
      username: username.trim(),
      email: email.trim() === "" ? null : email.trim(),
      grade,
      password,
    });
  };

  return (
    <AuthFrame
      title="Daftar sebagai guru"
      subtitle="Pakai kode undangan dari admin sekolahmu. Kodenya hanya berlaku untuk satu akun."
    >
      <form onSubmit={submit} className="flex flex-col gap-4" noValidate>
        {error !== undefined && <FormAlert tone="error">{error}</FormAlert>}
        <TextField
          label="Kode undangan"
          value={code}
          placeholder="AB3K-9MNP"
          onValueChange={setCode}
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          maxLength={12}
          className="[&_input]:font-mono [&_input]:tracking-[0.06em]"
          {...errorProp(shown.code)}
        />
        <TextField
          label="Nama tampilan"
          hint="Yang dilihat siswa, misalnya Bu Ani."
          value={nickname}
          onValueChange={setNickname}
          autoComplete="name"
          maxLength={40}
          {...errorProp(shown.nickname)}
        />
        <TextField
          label="Nama pengguna"
          hint="Untuk masuk. Huruf, angka, titik atau garis bawah."
          value={username}
          onValueChange={setUsername}
          autoComplete="username"
          autoCapitalize="none"
          spellCheck={false}
          {...errorProp(shown.username)}
        />
        <TextField
          label="Email (boleh kosong)"
          hint="Kalau diisi, bisa juga dipakai untuk masuk."
          type="email"
          value={email}
          onValueChange={setEmail}
          autoComplete="email"
          spellCheck={false}
          {...errorProp(shown.email)}
        />
        <GradePicker
          legend="Paling sering mengajar kelas berapa?"
          value={grade}
          onChange={setGrade}
          {...errorProp(shown.grade)}
        />
        <PasswordField
          label="Kata sandi"
          hint={`Minimal ${PASSWORD_MIN} karakter.`}
          value={password}
          onValueChange={setPassword}
          autoComplete="new-password"
          {...errorProp(shown.password)}
        />
        <PasswordField
          label="Ulangi kata sandi"
          value={confirm}
          onValueChange={setConfirm}
          autoComplete="new-password"
          {...errorProp(shown.confirm)}
        />
        <Button
          type="submit"
          size="lg"
          block
          loading={submitting}
          loadingLabel="Membuat akun…"
          className="mt-1"
        >
          Buat akun guru
        </Button>
      </form>
      <p className="m-0 text-center text-[16px] font-semibold text-ink-muted">
        Sudah punya akun?{" "}
        <AppLink
          href={loginHref}
          className="inline-flex min-h-12 items-center font-extrabold underline-offset-4 hover:underline"
        >
          Masuk
        </AppLink>
      </p>
    </AuthFrame>
  );
}
