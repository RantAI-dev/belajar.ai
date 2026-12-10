import { type FormEvent, useCallback, useEffect, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { AppLink, Button, Card, ErrorState, FormAlert, SelectField, TextField } from "../../ui";
import type { Class } from "./classes";

export type NewClass = { readonly name: string; readonly grade: number };

export type ClassesScreenProps = {
  readonly load: () => Promise<Result<readonly Class[], string>>;
  readonly create: (c: NewClass) => Promise<Result<Class, FormMessage>>;
  readonly classHref: (id: string) => string;
  /** The teacher's own grade, the form's first choice. */
  readonly defaultGrade: number;
};

type Data =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "ready"; readonly classes: readonly Class[] };

const GRADES = Array.from({ length: 12 }, (_, i) => i + 1);

/** A teacher's classes and the one form that makes another. */
export function ClassesScreen({ load, create, classHref, defaultGrade }: ClassesScreenProps) {
  const [data, setData] = useState<Data>({ kind: "loading" });

  const refresh = useCallback(async () => {
    setData({ kind: "loading" });
    const r = await load();
    setData(r.ok ? { kind: "ready", classes: r.value } : { kind: "failed", message: r.error });
  }, [load]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-1">
        <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">Kelasku</h1>
        <p className="m-0 max-w-[68ch] text-[16px] font-semibold text-ink-muted">
          Siswa bergabung dengan kode kelas, atau kamu buatkan akunnya. Dari sini kamu bisa memantau
          latihan mereka dan memberi tugas.
        </p>
      </div>
      <div className="grid items-start gap-5 lg:grid-cols-[minmax(0,1fr)_380px]">
        <Card padded={false} className="overflow-hidden">
          {data.kind === "failed" ? (
            <ErrorState message={data.message} onRetry={() => void refresh()} />
          ) : (
            <ClassList data={data} classHref={classHref} />
          )}
        </Card>
        <div className="lg:sticky lg:top-6">
          <NewClassCard
            defaultGrade={defaultGrade}
            onCreate={create}
            onCreated={(c) =>
              setData((d) =>
                d.kind === "ready" ? { kind: "ready", classes: [c, ...d.classes] } : d,
              )
            }
          />
        </div>
      </div>
    </div>
  );
}

function ClassList({
  data,
  classHref,
}: {
  readonly data: Exclude<Data, { kind: "failed" }>;
  readonly classHref: (id: string) => string;
}) {
  if (data.kind === "loading") {
    return (
      <ul className="m-0 list-none p-0" aria-busy="true">
        {[0, 1, 2].map((i) => (
          <li key={i} className="border-b-2 border-line px-5 py-5 last:border-b-0">
            <div className="h-5 w-1/2 animate-pulse rounded-chip bg-surface-alt motion-reduce:animate-none" />
          </li>
        ))}
      </ul>
    );
  }
  if (data.classes.length === 0) {
    return (
      <p className="m-0 px-5 py-12 text-center text-[16px] font-semibold text-ink-muted">
        Belum ada kelas. Buat yang pertama di samping; kodenya bisa langsung dibagikan ke siswa.
      </p>
    );
  }
  return (
    <ul className="m-0 list-none p-0">
      {data.classes.map((c) => (
        <li key={c.id} className="border-b-2 border-line last:border-b-0">
          <AppLink
            href={classHref(c.id)}
            className="flex flex-wrap items-center gap-x-6 gap-y-1 px-5 py-4 hover:bg-surface-alt focus-visible:outline-3 focus-visible:outline-offset-[-3px] focus-visible:outline-primary"
          >
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="text-[18px] font-extrabold text-ink">{c.name}</span>
              <span className="text-[15px] font-semibold text-ink-muted">
                Kelas {c.grade} · {c.memberCount} siswa
              </span>
            </span>
            <span className="text-[14px] font-bold text-ink-muted">
              Kode <span className="font-mono text-[15px] text-ink">{c.joinCode}</span>
            </span>
          </AppLink>
        </li>
      ))}
    </ul>
  );
}

function NewClassCard({
  defaultGrade,
  onCreate,
  onCreated,
}: {
  readonly defaultGrade: number;
  readonly onCreate: ClassesScreenProps["create"];
  readonly onCreated: (c: Class) => void;
}) {
  const [name, setName] = useState("");
  const [grade, setGrade] = useState(String(defaultGrade));
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<FormMessage | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (name.trim().length === 0) {
      setMessage({ form: null, fields: { name: "Isi nama kelasnya dulu." } });
      return;
    }
    setBusy(true);
    setMessage(null);
    const r = await onCreate({ name: name.trim(), grade: Number(grade) });
    setBusy(false);
    if (!r.ok) return setMessage(r.error);
    setName("");
    onCreated(r.value);
  };

  return (
    <Card
      as="form"
      onSubmit={(e) => void submit(e)}
      aria-labelledby="kelas-baru"
      className="flex flex-col gap-4"
    >
      <h2 id="kelas-baru" className="m-0 font-display text-[22px] font-semibold">
        Buat kelas
      </h2>
      <TextField
        label="Nama kelas"
        value={name}
        maxLength={80}
        placeholder="Mis. 7A IPA"
        onValueChange={setName}
        {...(message?.fields.name === undefined ? {} : { error: message.fields.name })}
      />
      <SelectField
        label="Kelas"
        value={grade}
        options={GRADES.map((g) => ({ value: String(g), label: `Kelas ${g}` }))}
        onValueChange={setGrade}
        {...(message?.fields.grade === undefined ? {} : { error: message.fields.grade })}
      />
      {message?.form && <FormAlert tone="error">{message.form}</FormAlert>}
      <Button type="submit" loading={busy} loadingLabel="Membuat…">
        Buat kelas
      </Button>
    </Card>
  );
}
