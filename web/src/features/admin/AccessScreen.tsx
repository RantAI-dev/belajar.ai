import { useCallback, useEffect, useRef, useState } from "react";
import type { FormMessage } from "../../contracts/messages";
import type { Result } from "../../contracts/result";
import { Button, Card, cx, ErrorState, SelectField } from "../../ui";
import {
  CAPABILITY_LABEL,
  type EngineKey,
  type IssuedEngineKey,
  keyPreview,
  type Tenant,
} from "./access";
import { IssuedKeyCard, type NewEngineKey, NewKeyPanel } from "./NewKeyPanel";
import { formatWhen } from "./rules";
import { type NewTenant, TenantsCard } from "./TenantsCard";

/** `off`: this server has no engine admin key, so there is nothing to retry. */
export type AccessProblem =
  | { readonly kind: "off" }
  | { readonly kind: "failed"; readonly message: string };

export type KeyPage = { readonly data: readonly EngineKey[]; readonly nextCursor: string | null };

export type AccessScreenProps = {
  readonly loadTenants: () => Promise<Result<readonly Tenant[], AccessProblem>>;
  readonly loadKeys: (
    tenant: string | null,
    cursor: string | null,
  ) => Promise<Result<KeyPage, AccessProblem>>;
  readonly createTenant: (tenant: NewTenant) => Promise<Result<Tenant, FormMessage>>;
  readonly createKey: (key: NewEngineKey) => Promise<Result<IssuedEngineKey, FormMessage>>;
  readonly revokeKey: (id: string) => Promise<Result<EngineKey, string>>;
};

type Data =
  | { readonly kind: "loading" }
  | { readonly kind: "problem"; readonly problem: AccessProblem }
  | {
      readonly kind: "ready";
      readonly tenants: readonly Tenant[];
      readonly keys: readonly EngineKey[];
      readonly next: string | null;
    };

type Side =
  | { readonly kind: "tenants" }
  | { readonly kind: "new-key" }
  | { readonly kind: "issued"; readonly issued: IssuedEngineKey };

/** Who may call the engine directly: tenants, their keys, and a way to cut one off at once. */
export function AccessScreen({
  loadTenants,
  loadKeys,
  createTenant,
  createKey,
  revokeKey,
}: AccessScreenProps) {
  const [filter, setFilter] = useState<string | null>(null);
  const [data, setData] = useState<Data>({ kind: "loading" });
  const [side, setSide] = useState<Side>({ kind: "tenants" });
  const [more, setMore] = useState<"idle" | "loading" | "failed">("idle");
  const [confirming, setConfirming] = useState<string | null>(null);
  const [revoking, setRevoking] = useState<string | null>(null);
  const [revokeError, setRevokeError] = useState<string | null>(null);
  const request = useRef(0);

  const fetchAll = useCallback(
    async (tenant: string | null) => {
      const mine = ++request.current;
      setData({ kind: "loading" });
      const [t, k] = await Promise.all([loadTenants(), loadKeys(tenant, null)]);
      if (mine !== request.current) return;
      if (!t.ok) return setData({ kind: "problem", problem: t.error });
      if (!k.ok) return setData({ kind: "problem", problem: k.error });
      setData({ kind: "ready", tenants: t.value, keys: k.value.data, next: k.value.nextCursor });
    },
    [loadTenants, loadKeys],
  );

  useEffect(() => {
    void fetchAll(filter);
  }, [fetchAll, filter]);

  const loadMore = async () => {
    if (data.kind !== "ready" || data.next === null) return;
    setMore("loading");
    const r = await loadKeys(filter, data.next);
    if (!r.ok) return setMore("failed");
    setMore("idle");
    setData({ ...data, keys: [...data.keys, ...r.value.data], next: r.value.nextCursor });
  };

  const revoke = async (key: EngineKey) => {
    setRevoking(key.id);
    setRevokeError(null);
    const r = await revokeKey(key.id);
    setRevoking(null);
    setConfirming(null);
    if (!r.ok) return setRevokeError(r.error);
    setData((d) =>
      d.kind === "ready" ? { ...d, keys: d.keys.map((k) => (k.id === key.id ? r.value : k)) } : d,
    );
  };

  if (data.kind === "problem" && data.problem.kind === "off") {
    return (
      <div className="flex flex-col gap-5">
        <Heading />
        <Card
          as="section"
          aria-labelledby="mati-title"
          className="flex max-w-[640px] flex-col gap-2"
        >
          <h2 id="mati-title" className="m-0 font-display text-[22px] font-semibold">
            Akses engine belum dinyalakan di server ini
          </h2>
          <p className="m-0 text-[16px] leading-relaxed font-semibold text-ink-muted">
            Isi <code className="font-mono text-ink">BELAJAR_ENGINE_ADMIN_KEY</code> di server
            dengan nilai <code className="font-mono text-ink">PILOT_ADMIN_KEY</code> milik engine,
            lalu jalankan ulang server. Engine juga perlu basis data kunci (
            <code className="font-mono text-ink">PILOT_DATABASE_URL</code>).
          </p>
        </Card>
      </div>
    );
  }

  const tenants = data.kind === "ready" ? data.tenants : [];
  const sidePanel =
    side.kind === "issued" ? (
      <IssuedKeyCard issued={side.issued} onDone={() => setSide({ kind: "tenants" })} />
    ) : side.kind === "new-key" ? (
      <NewKeyPanel
        tenants={tenants}
        initialTenant={filter}
        onCreate={createKey}
        onCancel={() => setSide({ kind: "tenants" })}
        onCreated={(issued) => {
          setSide({ kind: "issued", issued });
          void fetchAll(filter);
        }}
      />
    ) : (
      <TenantsCard
        tenants={tenants}
        onCreate={createTenant}
        onCreated={(tenant) =>
          setData((d) => (d.kind === "ready" ? { ...d, tenants: [...d.tenants, tenant] } : d))
        }
      />
    );

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <Heading />
        <Button
          disabled={data.kind !== "ready" || tenants.length === 0}
          onClick={() => setSide({ kind: "new-key" })}
        >
          Buat kunci
        </Button>
      </div>

      <div className="grid items-start gap-5 lg:grid-cols-[minmax(0,1fr)_400px]">
        <div className="flex min-w-0 flex-col gap-3">
          <div className="max-w-[360px]">
            <SelectField
              label="Tenant"
              value={filter ?? ""}
              options={[
                { value: "", label: "Semua tenant" },
                ...tenants.map((t) => ({ value: t.slug, label: t.name })),
              ]}
              onValueChange={(v) => setFilter(v.length > 0 ? v : null)}
            />
          </div>
          {revokeError !== null && (
            <p role="alert" className="m-0 text-[15px] font-bold text-oops-ink">
              {revokeError}
            </p>
          )}
          <Card padded={false} className="overflow-hidden">
            {data.kind === "problem" ? (
              <ErrorState
                message={data.problem.kind === "failed" ? data.problem.message : ""}
                onRetry={() => void fetchAll(filter)}
              />
            ) : (
              <KeyTable
                data={data}
                filtered={filter !== null}
                confirming={confirming}
                revoking={revoking}
                onConfirm={setConfirming}
                onRevoke={(k) => void revoke(k)}
              />
            )}
            {data.kind === "ready" && data.next !== null && (
              <div className="flex flex-wrap items-center gap-3 border-t-2 border-line px-4 py-3">
                <Button
                  variant="ghost"
                  loading={more === "loading"}
                  loadingLabel="Memuat…"
                  onClick={() => void loadMore()}
                >
                  Muat lebih banyak
                </Button>
                {more === "failed" && (
                  <span role="alert" className="text-[15px] font-bold text-oops-ink">
                    Gagal memuat. Coba lagi.
                  </span>
                )}
              </div>
            )}
          </Card>
        </div>
        <div className="lg:sticky lg:top-6">{sidePanel}</div>
      </div>
    </div>
  );
}

function Heading() {
  return (
    <div className="flex flex-col gap-1">
      <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">Akses engine</h1>
      <p className="m-0 max-w-[68ch] text-[16px] font-semibold text-ink-muted">
        Kunci API untuk sekolah atau mitra yang memakai belajar-engine langsung. Engine hanya
        menyimpan sidik kuncinya.
      </p>
    </div>
  );
}

type KeyTableProps = {
  readonly data: Exclude<Data, { kind: "problem" }>;
  readonly filtered: boolean;
  readonly confirming: string | null;
  readonly revoking: string | null;
  readonly onConfirm: (id: string | null) => void;
  readonly onRevoke: (key: EngineKey) => void;
};

function KeyTable({ data, filtered, confirming, revoking, onConfirm, onRevoke }: KeyTableProps) {
  return (
    <table className="w-full border-collapse text-left text-[15px]">
      <caption className="sr-only">Kunci API engine</caption>
      <thead className="max-md:sr-only">
        <tr className="border-b-2 border-line text-[14px] font-extrabold text-ink-muted">
          <th scope="col" className="px-4 py-3">
            Kunci
          </th>
          <th scope="col" className="px-4 py-3">
            Akses
          </th>
          <th scope="col" className="px-4 py-3 whitespace-nowrap max-xl:hidden">
            Terakhir dipakai
          </th>
          <th scope="col" className="px-4 py-3">
            Status
          </th>
        </tr>
      </thead>
      <tbody aria-busy={data.kind === "loading"}>
        {data.kind === "loading" &&
          [0, 1, 2].map((i) => (
            <tr key={i} className="border-b-2 border-line last:border-b-0">
              <td colSpan={4} className="px-4 py-4">
                <div className="h-5 w-2/3 animate-pulse rounded-chip bg-surface-alt motion-reduce:animate-none" />
              </td>
            </tr>
          ))}
        {data.kind === "ready" && data.keys.length === 0 && (
          <tr>
            <td
              colSpan={4}
              className="px-4 py-10 text-center text-[16px] font-semibold text-ink-muted"
            >
              {filtered
                ? "Tenant ini belum punya kunci."
                : data.tenants.length === 0
                  ? "Belum ada kunci. Tambah tenant dulu, lalu buat kuncinya."
                  : "Belum ada kunci. Buat yang pertama dengan tombol di atas."}
            </td>
          </tr>
        )}
        {data.kind === "ready" &&
          data.keys.map((k) => {
            const revoked = k.revokedAt !== null && k.revokedAt !== undefined;
            return (
              <tr
                key={k.id}
                className={cx(
                  "border-b-2 border-line last:border-b-0 max-md:flex max-md:flex-wrap max-md:gap-x-3 max-md:gap-y-1 max-md:px-4 max-md:py-3",
                  revoked && "text-ink-muted",
                )}
              >
                <th scope="row" className="px-4 py-3 font-normal max-md:w-full max-md:p-0">
                  <span className="block text-[16px] font-extrabold">{k.label}</span>
                  <span className="block font-mono text-[14px] font-semibold text-ink-muted">
                    {keyPreview(k.keyPrefix)} · {k.tenantSlug}
                  </span>
                </th>
                <td className="px-4 py-3 font-bold whitespace-nowrap max-md:p-0">
                  Kelas {k.grade} · {CAPABILITY_LABEL[k.capability]}
                </td>
                <td className="px-4 py-3 font-semibold whitespace-nowrap text-ink-muted tabular-nums max-xl:hidden">
                  {k.lastUsedAt ? formatWhen(k.lastUsedAt) : "Belum pernah"}
                </td>
                <td className="px-4 py-3 max-md:w-full max-md:p-0">
                  {revoked ? (
                    <span className="font-bold whitespace-nowrap">
                      Dicabut {formatWhen(k.revokedAt ?? "")}
                    </span>
                  ) : confirming === k.id ? (
                    <span className="flex flex-wrap items-center gap-2">
                      <span className="font-bold">Cabut sekarang?</span>
                      <Button
                        loading={revoking === k.id}
                        loadingLabel="Mencabut…"
                        onClick={() => onRevoke(k)}
                      >
                        Ya, cabut
                      </Button>
                      <Button variant="ghost" onClick={() => onConfirm(null)}>
                        Batal
                      </Button>
                    </span>
                  ) : (
                    <span className="flex flex-wrap items-center gap-3">
                      <span className="inline-flex items-center gap-2 font-bold whitespace-nowrap">
                        <span aria-hidden="true" className="size-2.5 rounded-full bg-success" />
                        Aktif
                      </span>
                      <Button
                        variant="ghost"
                        aria-label={`Cabut kunci ${k.label}`}
                        onClick={() => onConfirm(k.id)}
                      >
                        Cabut
                      </Button>
                    </span>
                  )}
                </td>
              </tr>
            );
          })}
      </tbody>
    </table>
  );
}
