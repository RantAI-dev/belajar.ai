import { type FormEvent, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, FormAlert, TextField } from "../../ui";

export type JoinedClass = { readonly name: string };

export type JoinClassCardProps = {
  readonly onJoin: (code: string) => Promise<Result<JoinedClass, FormMessage>>;
};

/** A student types the code their teacher shared; the class's assignments then show on Beranda. */
export function JoinClassCard({ onJoin }: JoinClassCardProps) {
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [joined, setJoined] = useState<string | null>(null);
  const [problem, setProblem] = useState<FormMessage | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    if (code.trim().length === 0) {
      setProblem({ form: null, fields: { code: "Tulis kode kelas dari gurumu, ya." } });
      return;
    }
    setBusy(true);
    setProblem(null);
    setJoined(null);
    const r = await onJoin(code.trim());
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    setCode("");
    setJoined(r.value.name);
  };

  return (
    <Card
      as="form"
      onSubmit={(e) => void submit(e)}
      aria-labelledby="gabung-title"
      className="flex flex-col gap-4"
    >
      <div className="flex flex-col gap-1">
        <h2 id="gabung-title" className="m-0 font-display text-[22px] font-semibold">
          Gabung kelas
        </h2>
        <p className="m-0 text-[16px] font-semibold text-ink-muted">
          Punya kode dari guru? Masukkan di sini supaya tugas dari gurumu muncul di Beranda.
        </p>
      </div>
      {joined !== null && (
        <FormAlert tone="success">{`Berhasil! Kamu sekarang anggota ${joined}.`}</FormAlert>
      )}
      {problem?.form && <FormAlert tone="error">{problem.form}</FormAlert>}
      <div className="flex flex-wrap items-end gap-3">
        <div className="min-w-0 flex-1 basis-[200px]">
          <TextField
            label="Kode kelas"
            value={code}
            placeholder="AB12-CD34"
            maxLength={12}
            autoCapitalize="characters"
            autoComplete="off"
            spellCheck={false}
            onValueChange={setCode}
            {...(problem?.fields.code === undefined ? {} : { error: problem.fields.code })}
          />
        </div>
        <Button type="submit" variant="secondary" loading={busy} loadingLabel="Bergabung…">
          Gabung
        </Button>
      </div>
    </Card>
  );
}
