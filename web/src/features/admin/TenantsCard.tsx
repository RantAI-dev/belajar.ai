import { type FormEvent, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, FormAlert, TextField } from "../../ui";
import { SLUG, slugify, type Tenant } from "./access";

export type NewTenant = { readonly slug: string; readonly name: string };

export type TenantsCardProps = {
  readonly tenants: readonly Tenant[];
  readonly onCreate: (tenant: NewTenant) => Promise<Result<Tenant, FormMessage>>;
  readonly onCreated: (tenant: Tenant) => void;
};

type Errors = Partial<Record<"name" | "slug", string>>;

const errorProp = (message: string | undefined) =>
  message === undefined ? {} : { error: message };

/** The schools and partners that call the engine; each key belongs to one. */
export function TenantsCard({ tenants, onCreate, onCreated }: TenantsCardProps) {
  const [name, setName] = useState("");
  const [slug, setSlug] = useState("");
  // Until the admin types a slug, it follows the name.
  const [slugTouched, setSlugTouched] = useState(false);
  const [errors, setErrors] = useState<Errors>({});
  const [problem, setProblem] = useState<FormMessage | null>(null);
  const [busy, setBusy] = useState(false);

  const shownSlug = slugTouched ? slug : slugify(name);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    const values = { name: name.trim(), slug: shownSlug.trim() };
    const found: Errors = {
      ...(values.name.length === 0 ? { name: "Tulis nama sekolah atau mitranya." } : {}),
      ...(SLUG.test(values.slug)
        ? {}
        : { slug: "Huruf kecil, angka dan tanda hubung saja, tanpa spasi." }),
    };
    setErrors(found);
    setProblem(null);
    if (Object.keys(found).length > 0) return;
    setBusy(true);
    const r = await onCreate(values);
    setBusy(false);
    if (!r.ok) {
      setProblem(r.error);
      return;
    }
    setName("");
    setSlug("");
    setSlugTouched(false);
    onCreated(r.value);
  };

  return (
    <Card as="section" aria-labelledby="tenant-title" className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <h2 id="tenant-title" className="m-0 font-display text-[22px] font-semibold">
          Tenant
        </h2>
        <p className="m-0 text-[15px] font-semibold text-ink-muted">
          Sekolah atau mitra yang memanggil engine. Setiap kunci milik satu tenant.
        </p>
      </div>

      {tenants.length === 0 ? (
        <p className="m-0 rounded-[14px] bg-surface-alt px-4 py-3 text-[15px] font-semibold text-ink-muted">
          Belum ada tenant. Tambahkan yang pertama di bawah.
        </p>
      ) : (
        <ul className="m-0 flex list-none flex-col p-0">
          {tenants.map((t) => (
            <li
              key={t.id}
              className="flex flex-wrap items-baseline justify-between gap-x-3 border-b-2 border-line py-2.5 last:border-b-0"
            >
              <span className="text-[16px] font-extrabold">{t.name}</span>
              <span className="font-mono text-[14px] font-semibold text-ink-muted">{t.slug}</span>
            </li>
          ))}
        </ul>
      )}

      <form
        onSubmit={submit}
        aria-label="Tambah tenant"
        className="flex flex-col gap-3 border-t-2 border-line pt-4"
      >
        {problem?.form !== undefined && problem.form !== null && (
          <FormAlert tone="error">{problem.form}</FormAlert>
        )}
        <TextField
          label="Nama tenant"
          value={name}
          onValueChange={setName}
          maxLength={200}
          {...errorProp(problem?.fields.name ?? errors.name)}
        />
        <TextField
          label="Slug"
          hint="Nama pendek untuk kunci. Tidak bisa diubah nanti."
          value={shownSlug}
          onValueChange={(v) => {
            setSlugTouched(true);
            setSlug(v);
          }}
          maxLength={64}
          autoComplete="off"
          spellCheck={false}
          {...errorProp(problem?.fields.slug ?? errors.slug)}
        />
        <div>
          <Button type="submit" variant="secondary" loading={busy} loadingLabel="Menambah…">
            Tambah tenant
          </Button>
        </div>
      </form>
    </Card>
  );
}
