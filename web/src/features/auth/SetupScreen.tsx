import { type FormEvent, useState } from "react";
import { AppLink, Button, FormAlert, PasswordField, TextField } from "../../ui";
import { AuthFrame } from "./AuthFrame";
import { noErrors, type SetupErrors, validateSetup } from "./accountForms";
import { PASSWORD_MIN } from "./validate";

export type SetupSubmit = {
  readonly setupToken: string;
  readonly nickname: string;
  readonly username: string;
  readonly email: string;
  readonly password: string;
};

/** `checking`: asking the server; `open`: no superadmin yet; `done`: setup already happened. */
export type SetupPhase = "checking" | "open" | "done";

export type SetupScreenProps = {
  readonly phase: SetupPhase;
  readonly onSubmit: (values: SetupSubmit) => void;
  readonly loginHref: string;
  readonly submitting?: boolean;
  readonly error?: string;
  /** Errors the server sent back, by field (e.g. the username is taken). */
  readonly serverErrors?: SetupErrors;
};

const errorProp = (message: string | undefined) =>
  message === undefined ? {} : { error: message };

/** The first-run page: whoever installed the app creates the first superadmin with the log's token. */
export function SetupScreen({
  phase,
  onSubmit,
  loginHref,
  submitting = false,
  error,
  serverErrors = {},
}: SetupScreenProps) {
  const [setupToken, setSetupToken] = useState("");
  const [nickname, setNickname] = useState("");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [errors, setErrors] = useState<SetupErrors>({});
  const shown: SetupErrors = { ...serverErrors, ...errors };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const values = { setupToken, nickname, username, email, password, confirm };
    const found = validateSetup(values);
    setErrors(found);
    if (!noErrors(found)) return;
    onSubmit({
      setupToken: setupToken.trim(),
      nickname: nickname.trim(),
      username: username.trim(),
      email: email.trim(),
      password,
    });
  };

  if (phase !== "open") {
    return (
      <AuthFrame
        title={phase === "checking" ? "Sebentar…" : "Sudah siap dipakai"}
        subtitle={
          phase === "checking"
            ? "Aku cek dulu apakah aplikasi ini perlu disiapkan."
            : "Superadmin pertama sudah dibuat. Akun baru sekarang dibuat dari halaman Admin."
        }
      >
        {phase === "done" && (
          <AppLink
            href={loginHref}
            className="inline-flex min-h-12 items-center justify-center rounded-[16px] bg-primary px-5 text-[19px] font-extrabold text-on-fill hover:bg-primary-strong"
          >
            Ke halaman Masuk
          </AppLink>
        )}
      </AuthFrame>
    );
  }

  return (
    <AuthFrame
      title="Siapkan aplikasi"
      subtitle="Buat akun superadmin pertama. Dia yang nanti menambah admin, guru dan siswa."
    >
      <form onSubmit={submit} className="flex flex-col gap-4" noValidate>
        {error !== undefined && <FormAlert tone="error">{error}</FormAlert>}
        <TextField
          label="Token setup"
          hint="Tercetak satu kali di log server saat aplikasi pertama kali jalan."
          value={setupToken}
          onValueChange={setSetupToken}
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          className="[&_input]:font-mono [&_input]:tracking-[0.06em]"
          {...errorProp(shown.setupToken)}
        />
        <TextField
          label="Nama tampilan"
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
          label="Email"
          type="email"
          value={email}
          onValueChange={setEmail}
          autoComplete="email"
          spellCheck={false}
          {...errorProp(shown.email)}
        />
        <PasswordField
          label="Kata sandi"
          hint={`Minimal ${PASSWORD_MIN} karakter. Akun ini memegang seluruh aplikasi.`}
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
          loadingLabel="Menyiapkan…"
          className="mt-1"
        >
          Buat superadmin
        </Button>
      </form>
    </AuthFrame>
  );
}
