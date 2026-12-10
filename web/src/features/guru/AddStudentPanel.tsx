import { type FormEvent, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, FormAlert, TextField } from "../../ui";
import type { AddedStudent } from "./classes";

export type NewStudent = { readonly nickname: string; readonly username: string };

/** "Budi Santoso" → "budi.santoso": a starting username the teacher may still edit. */
export const usernameFrom = (nickname: string): string =>
  nickname
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ".")
    .replace(/^\.+|\.+$/g, "")
    .slice(0, 32);

export type AddStudentPanelProps = {
  readonly joinCode: string;
  readonly onAdd: (s: NewStudent) => Promise<Result<AddedStudent, FormMessage>>;
  readonly onAdded: (added: AddedStudent) => void;
};

/** A student with no account yet: the teacher makes it, the student finishes it with the code. */
export function AddStudentPanel({ joinCode, onAdd, onAdded }: AddStudentPanelProps) {
  const [nickname, setNickname] = useState("");
  const [username, setUsername] = useState("");
  const [touched, setTouched] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<FormMessage | null>(null);
  const shownUsername = touched ? username : usernameFrom(nickname);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setMessage(null);
    const r = await onAdd({ nickname: nickname.trim(), username: shownUsername.trim() });
    setBusy(false);
    if (!r.ok) return setMessage(r.error);
    setNickname("");
    setUsername("");
    setTouched(false);
    onAdded(r.value);
  };

  return (
    <Card
      as="form"
      onSubmit={(e) => void submit(e)}
      aria-labelledby="siswa-baru"
      className="flex flex-col gap-4"
    >
      <div className="flex flex-col gap-1">
        <h2 id="siswa-baru" className="m-0 font-display text-[22px] font-semibold">
          Tambah siswa
        </h2>
        <p className="m-0 text-[15px] font-semibold text-ink-muted">
          Untuk siswa yang belum punya akun. Yang sudah punya cukup memakai kode kelas{" "}
          <span className="font-mono whitespace-nowrap text-ink">{joinCode}</span>.
        </p>
      </div>
      <TextField
        label="Nama panggilan"
        value={nickname}
        maxLength={40}
        onValueChange={setNickname}
        {...(message?.fields.nickname === undefined ? {} : { error: message.fields.nickname })}
      />
      <TextField
        label="Nama pengguna"
        hint="Huruf, angka, titik atau garis bawah. Dipakai siswa untuk masuk."
        value={shownUsername}
        maxLength={32}
        autoCapitalize="none"
        spellCheck={false}
        onValueChange={(v) => {
          setTouched(true);
          setUsername(v);
        }}
        {...(message?.fields.username === undefined ? {} : { error: message.fields.username })}
      />
      {message?.form && <FormAlert tone="error">{message.form}</FormAlert>}
      <Button type="submit" loading={busy} loadingLabel="Membuat akun…">
        Buat akun siswa
      </Button>
    </Card>
  );
}
