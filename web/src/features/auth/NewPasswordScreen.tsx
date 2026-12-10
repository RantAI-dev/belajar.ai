import { type FormEvent, useState } from "react";
import { Button, FormAlert, PasswordField } from "../../ui";
import { AuthFrame } from "./AuthFrame";
import { type NewPasswordErrors, noErrors, validateNewPassword } from "./accountForms";
import { PASSWORD_MIN } from "./validate";

export type NewPasswordScreenProps = {
  readonly onSubmit: (values: { readonly current: string; readonly next: string }) => void;
  readonly onLogout: () => void;
  readonly submitting?: boolean;
  readonly error?: string;
  /** Errors the server sent back, by field (e.g. the current password is wrong). */
  readonly serverErrors?: NewPasswordErrors;
};

const errorProp = (message: string | undefined) =>
  message === undefined ? {} : { error: message };

/** Shown instead of every page while the account must change its password before going on. */
export function NewPasswordScreen({
  onSubmit,
  onLogout,
  submitting = false,
  error,
  serverErrors = {},
}: NewPasswordScreenProps) {
  const [current, setCurrent] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [errors, setErrors] = useState<NewPasswordErrors>({});
  const shown: NewPasswordErrors = { ...serverErrors, ...errors };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const found = validateNewPassword({ current, password, confirm });
    setErrors(found);
    if (noErrors(found)) onSubmit({ current, next: password });
  };

  return (
    <AuthFrame
      title="Ganti kata sandi dulu"
      subtitle="Demi keamanan akunmu, buat kata sandi baru sebelum lanjut belajar."
    >
      <form onSubmit={submit} className="flex flex-col gap-4" noValidate>
        {error !== undefined && <FormAlert tone="error">{error}</FormAlert>}
        <PasswordField
          label="Kata sandi sekarang"
          value={current}
          onValueChange={setCurrent}
          autoComplete="current-password"
          {...errorProp(shown.current)}
        />
        <PasswordField
          label="Kata sandi baru"
          hint={`Minimal ${PASSWORD_MIN} karakter.`}
          value={password}
          onValueChange={setPassword}
          autoComplete="new-password"
          {...errorProp(shown.password)}
        />
        <PasswordField
          label="Ulangi kata sandi baru"
          value={confirm}
          onValueChange={setConfirm}
          autoComplete="new-password"
          {...errorProp(shown.confirm)}
        />
        <Button type="submit" size="lg" block loading={submitting} loadingLabel="Menyimpan…">
          Simpan dan lanjut
        </Button>
      </form>
      <Button variant="ghost" onClick={onLogout} className="self-center">
        Keluar
      </Button>
    </AuthFrame>
  );
}
