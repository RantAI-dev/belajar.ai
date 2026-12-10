import { type FormEvent, useState } from "react";
import { AppLink, Button, FormAlert, PasswordField, TextField } from "../../ui";
import { AuthFrame } from "./AuthFrame";
import { type ActivateErrors, noErrors, normalizeCode, validateActivate } from "./accountForms";
import type { StageOutcome } from "./MascotStage";
import { PASSWORD_MIN } from "./validate";

export type ActivateSubmit = {
  readonly username: string;
  readonly code: string;
  readonly newPassword: string;
};

export type ActivateScreenProps = {
  readonly onSubmit: (values: ActivateSubmit) => void;
  readonly loginHref: string;
  /** From `?u=` on the printed slip, so the student only types the code. */
  readonly initialUsername?: string;
  readonly submitting?: boolean;
  /** One sentence for the whole form: a wrong, used or expired code reads the same. */
  readonly error?: string;
  readonly outcome?: StageOutcome;
};

const errorProp = (message: string | undefined) =>
  message === undefined ? {} : { error: message };

/** A new account, or a forgotten password: both start from a code a teacher or admin handed out. */
export function ActivateScreen({
  onSubmit,
  loginHref,
  initialUsername = "",
  submitting = false,
  error,
  outcome,
}: ActivateScreenProps) {
  const [username, setUsername] = useState(initialUsername);
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [errors, setErrors] = useState<ActivateErrors>({});
  const welcomed = outcome?.kind === "success";

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const found = validateActivate({ username, code, password, confirm });
    setErrors(found);
    if (!noErrors(found)) return;
    onSubmit({ username: username.trim(), code: normalizeCode(code), newPassword: password });
  };

  return (
    <AuthFrame
      title="Aktifkan akun"
      subtitle="Dapat kode dari guru atau admin? Masukkan di sini, lalu buat kata sandimu sendiri."
      outcome={outcome}
    >
      <form onSubmit={submit} className="flex flex-col gap-4" noValidate>
        {error !== undefined && !welcomed && (
          <FormAlert key={outcome?.key ?? 0} tone="error">
            {error}
          </FormAlert>
        )}
        {welcomed && <FormAlert tone="success">Akunmu sudah aktif. Selamat datang!</FormAlert>}
        <TextField
          label="Nama pengguna"
          value={username}
          onValueChange={setUsername}
          autoComplete="username"
          autoCapitalize="none"
          spellCheck={false}
          {...errorProp(errors.username)}
        />
        <TextField
          label="Kode"
          hint="8 huruf dan angka, tertulis di kartu akunmu."
          value={code}
          onValueChange={setCode}
          onBlur={() => setCode((c) => (c.trim().length === 0 ? c : normalizeCode(c)))}
          autoComplete="one-time-code"
          autoCapitalize="characters"
          spellCheck={false}
          inputMode="text"
          maxLength={11}
          className="[&_input]:font-mono [&_input]:tracking-[0.12em] [&_input]:uppercase"
          {...errorProp(errors.code)}
        />
        <PasswordField
          label="Kata sandi baru"
          hint={`Minimal ${PASSWORD_MIN} karakter. Jangan beri tahu teman, ya.`}
          value={password}
          onValueChange={setPassword}
          autoComplete="new-password"
          {...errorProp(errors.password)}
        />
        <PasswordField
          label="Ulangi kata sandi baru"
          value={confirm}
          onValueChange={setConfirm}
          autoComplete="new-password"
          {...errorProp(errors.confirm)}
        />
        <Button
          type="submit"
          size="lg"
          block
          loading={submitting || welcomed}
          loadingLabel="Sebentar…"
          className="mt-1"
        >
          Aktifkan dan masuk
        </Button>
      </form>
      <p className="m-0 text-center text-[16px] font-semibold text-ink-muted">
        Sudah punya kata sandi?{" "}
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
