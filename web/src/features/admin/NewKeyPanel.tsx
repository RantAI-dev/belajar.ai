import { type FormEvent, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, FormAlert, SelectField, TextField } from "../../ui";
import { type Grade, isGrade } from "../auth";
import {
  CAPABILITIES,
  CAPABILITY_LABEL,
  type Capability,
  type IssuedEngineKey,
  isCapability,
  type Tenant,
} from "./access";
import { GRADE_OPTIONS } from "./CreateUserPanel";

export type NewEngineKey = {
  readonly tenantSlug: string;
  readonly label: string;
  readonly grade: Grade;
  readonly capability: Capability;
};

export type NewKeyPanelProps = {
  readonly tenants: readonly Tenant[];
  readonly initialTenant: string | null;
  readonly onCreate: (key: NewEngineKey) => Promise<Result<IssuedEngineKey, FormMessage>>;
  readonly onCreated: (issued: IssuedEngineKey) => void;
  readonly onCancel: () => void;
};

const CAPABILITY_HINT: Readonly<Record<Capability, string>> = {
  ask: "Tanya jawab bebas dari buku.",
  learn: "Sesi belajar per bab.",
  practice: "Membuat dan menilai latihan soal.",
};

/** A key opens one grade's books through one assistant: the engine refuses everything else. */
export function NewKeyPanel({
  tenants,
  initialTenant,
  onCreate,
  onCreated,
  onCancel,
}: NewKeyPanelProps) {
  const [tenant, setTenant] = useState(initialTenant ?? tenants[0]?.slug ?? "");
  const [label, setLabel] = useState("");
  const [grade, setGrade] = useState<Grade>(7);
  const [capability, setCapability] = useState<Capability>("ask");
  const [labelError, setLabelError] = useState<string | null>(null);
  const [problem, setProblem] = useState<FormMessage | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    const trimmed = label.trim();
    setLabelError(trimmed.length === 0 ? "Beri nama supaya kuncinya mudah dikenali." : null);
    setProblem(null);
    if (trimmed.length === 0) return;
    setBusy(true);
    const r = await onCreate({ tenantSlug: tenant, label: trimmed, grade, capability });
    setBusy(false);
    if (r.ok) onCreated(r.value);
    else setProblem(r.error);
  };

  const shownLabelError = problem?.fields.label ?? labelError ?? undefined;

  return (
    <Card as="form" onSubmit={submit} aria-labelledby="kunci-title" className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <h2 id="kunci-title" className="m-0 font-display text-[22px] font-semibold">
          Buat kunci API
        </h2>
        <p className="m-0 text-[15px] font-semibold text-ink-muted">
          Satu kunci untuk satu kelas dan satu asisten. Kuncinya tampil sekali setelah dibuat.
        </p>
      </div>
      {problem?.form !== undefined && problem.form !== null && (
        <FormAlert tone="error">{problem.form}</FormAlert>
      )}
      <SelectField
        label="Tenant"
        value={tenant}
        options={tenants.map((t) => ({ value: t.slug, label: `${t.name} (${t.slug})` }))}
        onValueChange={setTenant}
      />
      <TextField
        label="Nama kunci"
        placeholder="Aplikasi kelas 7, Latihan"
        value={label}
        onValueChange={setLabel}
        maxLength={200}
        {...(shownLabelError === undefined ? {} : { error: shownLabelError })}
      />
      <div className="grid gap-4 sm:grid-cols-2">
        <SelectField
          label="Kelas"
          value={String(grade)}
          options={GRADE_OPTIONS}
          onValueChange={(v) => {
            const n = Number(v);
            if (isGrade(n)) setGrade(n);
          }}
        />
        <SelectField
          label="Asisten"
          hint={CAPABILITY_HINT[capability]}
          value={capability}
          options={CAPABILITIES.map((c) => ({ value: c, label: CAPABILITY_LABEL[c] }))}
          onValueChange={(v) => {
            if (isCapability(v)) setCapability(v);
          }}
        />
      </div>
      <div className="flex flex-wrap items-center gap-3">
        <Button type="submit" loading={busy} loadingLabel="Membuat…">
          Buat kunci
        </Button>
        <Button variant="ghost" onClick={onCancel}>
          Batal
        </Button>
      </div>
    </Card>
  );
}

export type IssuedKeyCardProps = {
  readonly issued: IssuedEngineKey;
  readonly onDone: () => void;
};

/** The only time the secret is on screen: the engine keeps just its hash. */
export function IssuedKeyCard({ issued, onDone }: IssuedKeyCardProps) {
  const [copied, setCopied] = useState<"idle" | "done" | "failed">("idle");

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(issued.key);
      setCopied("done");
    } catch {
      setCopied("failed");
    }
  };

  return (
    <Card tone="warm" as="section" aria-labelledby="kunci-baru" className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <h2 id="kunci-baru" className="m-0 font-display text-[22px] font-semibold">
          Kunci baru: {issued.label}
        </h2>
        <p className="m-0 text-[15px] font-semibold text-warm-ink">
          Salin sekarang dan simpan di pengelola rahasia. Setelah ditutup, kunci ini tidak bisa
          dilihat lagi; kalau hilang, cabut lalu buat yang baru.
        </p>
      </div>
      <output
        aria-label="Kunci API"
        className="block rounded-[14px] border-2 border-sun-edge bg-surface px-4 py-3 font-mono text-[15px] font-semibold break-all select-all"
      >
        {issued.key}
      </output>
      <p className="m-0 text-[15px] font-bold">
        {issued.tenantSlug} · Kelas {issued.grade} · {CAPABILITY_LABEL[issued.capability]}
      </p>
      <div className="flex flex-wrap items-center gap-3">
        <Button onClick={() => void copy()}>Salin kunci</Button>
        <Button variant="ghost" onClick={onDone}>
          Selesai
        </Button>
        <span role="status" className="text-[15px] font-bold text-ink-muted">
          {copied === "done"
            ? "Tersalin."
            : copied === "failed"
              ? "Gagal menyalin. Pilih teksnya lalu salin manual."
              : ""}
        </span>
      </div>
    </Card>
  );
}
