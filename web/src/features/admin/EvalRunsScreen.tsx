import { useCallback, useEffect, useRef, useState } from "react";
import type { Result } from "../../contracts/result";
import { AppLink, Button, Card, cx, ErrorState } from "../../ui";
import {
  type EvalKind,
  type EvalRun,
  isActive,
  KIND_HINT,
  KIND_LABEL,
  RUN_STATUS_LABEL,
  runDuration,
  runErrorText,
  shortCommit,
} from "./eval";
import { formatWhen } from "./rules";

export type EvalRunPage = {
  readonly data: readonly EvalRun[];
  readonly nextCursor: string | null;
  /** Whether this server has an eval worker to run what is queued. */
  readonly canRun: boolean;
};

export type EvalRunsScreenProps = {
  readonly load: (cursor: string | null) => Promise<Result<EvalRunPage, string>>;
  readonly queue: (kind: EvalKind) => Promise<Result<EvalRun, string>>;
  readonly runHref: (id: string) => string;
  /** How often to refresh while a run is queued or running. */
  readonly pollMs?: number;
};

type Data =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | {
      readonly kind: "ready";
      readonly runs: readonly EvalRun[];
      readonly next: string | null;
      readonly canRun: boolean;
    };

/** The answer-quality runs: start one, watch it, open its cases. */
export function EvalRunsScreen({ load, queue, runHref, pollMs = 5000 }: EvalRunsScreenProps) {
  const [data, setData] = useState<Data>({ kind: "loading" });
  const [starting, setStarting] = useState<EvalKind | null>(null);
  const [startError, setStartError] = useState<string | null>(null);
  const [more, setMore] = useState<"idle" | "loading" | "failed">("idle");
  const request = useRef(0);

  const refresh = useCallback(
    async (quiet: boolean) => {
      const mine = ++request.current;
      if (!quiet) setData({ kind: "loading" });
      const r = await load(null);
      if (mine !== request.current) return;
      if (!r.ok) {
        // A failed background refresh keeps what is on screen; only a first load shows the error.
        if (!quiet) setData({ kind: "failed", message: r.error });
        return;
      }
      setData({
        kind: "ready",
        runs: r.value.data,
        next: r.value.nextCursor,
        canRun: r.value.canRun,
      });
    },
    [load],
  );

  useEffect(() => {
    void refresh(false);
  }, [refresh]);

  const active = data.kind === "ready" ? data.runs.find(isActive) : undefined;
  useEffect(() => {
    if (active === undefined) return;
    const timer = window.setInterval(() => void refresh(true), pollMs);
    return () => window.clearInterval(timer);
  }, [active, refresh, pollMs]);

  const start = async (kind: EvalKind) => {
    setStarting(kind);
    setStartError(null);
    const r = await queue(kind);
    setStarting(null);
    if (!r.ok) return setStartError(r.error);
    await refresh(true);
  };

  const loadMore = async () => {
    if (data.kind !== "ready" || data.next === null) return;
    setMore("loading");
    const r = await load(data.next);
    if (!r.ok) return setMore("failed");
    setMore("idle");
    setData({ ...data, runs: [...data.runs, ...r.value.data], next: r.value.nextCursor });
  };

  const canRun = data.kind === "ready" && data.canRun;
  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">
            Kualitas jawaban
          </h1>
          <p className="m-0 max-w-[68ch] text-[16px] font-semibold text-ink-muted">
            Uji Tanya, Belajar dan Latihan dengan soal yang jawabannya sudah diketahui. Run berjalan
            satu per satu supaya buku dan modelnya tidak kewalahan.
          </p>
        </div>
        {canRun && (
          <div className="flex flex-wrap gap-2">
            {(["smoke", "golden"] as const).map((kind) => (
              <Button
                key={kind}
                variant={kind === "smoke" ? "primary" : "secondary"}
                disabled={active !== undefined || starting !== null}
                loading={starting === kind}
                loadingLabel="Mengantre…"
                title={KIND_HINT[kind]}
                onClick={() => void start(kind)}
              >
                Jalankan {KIND_LABEL[kind].toLowerCase()}
              </Button>
            ))}
          </div>
        )}
      </div>

      {startError !== null && (
        <p role="alert" className="m-0 text-[15px] font-bold text-oops-ink">
          {startError}
        </p>
      )}
      {active !== undefined && <ActiveRun run={active} href={runHref(active.id)} />}

      {data.kind === "ready" && !data.canRun && (
        <Card
          as="section"
          aria-labelledby="eval-mati"
          className="flex max-w-[640px] flex-col gap-2"
        >
          <h2 id="eval-mati" className="m-0 font-display text-[22px] font-semibold">
            Worker eval belum dipasang di server ini
          </h2>
          <p className="m-0 text-[16px] leading-relaxed font-semibold text-ink-muted">
            Isi <code className="font-mono text-ink">BELAJAR_EVAL_WORKER_TOKEN</code> di server,
            lalu jalankan <code className="font-mono text-ink">eval/worker.ts</code> dengan token
            yang sama. Run lama tetap bisa dibaca di bawah.
          </p>
        </Card>
      )}

      <Card padded={false} className="overflow-hidden">
        {data.kind === "failed" ? (
          <ErrorState message={data.message} onRetry={() => void refresh(false)} />
        ) : (
          <RunTable data={data} runHref={runHref} />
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
  );
}

function ActiveRun({ run, href }: { readonly run: EvalRun; readonly href: string }) {
  const since = run.startedAt ?? run.createdAt;
  return (
    <div
      role="status"
      className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-card border-2 border-primary bg-primary-soft px-5 py-4"
    >
      <span
        aria-hidden="true"
        className="size-3 animate-pulse rounded-full bg-primary motion-reduce:animate-none"
      />
      <span className="text-[16px] font-extrabold text-primary-ink">
        {KIND_LABEL[run.kind]} {run.status === "running" ? "sedang berjalan" : "menunggu worker"}
      </span>
      <span className="text-[15px] font-semibold text-primary-ink tabular-nums">
        sejak {formatWhen(since)}
      </span>
      <AppLink
        href={href}
        className="ml-auto text-[15px] font-extrabold text-primary-ink underline underline-offset-4"
      >
        Lihat run
      </AppLink>
    </div>
  );
}

const STATUS_DOT: Readonly<Record<EvalRun["status"], string>> = {
  queued: "bg-line-strong",
  running: "bg-primary",
  done: "bg-success",
  failed: "bg-oops",
};

function RunTable({
  data,
  runHref,
}: {
  readonly data: Exclude<Data, { kind: "failed" }>;
  readonly runHref: (id: string) => string;
}) {
  return (
    <table className="w-full border-collapse text-left text-[15px]">
      <caption className="sr-only">Run uji kualitas jawaban</caption>
      <thead className="max-md:sr-only">
        <tr className="border-b-2 border-line text-[14px] font-extrabold text-ink-muted">
          <th scope="col" className="px-4 py-3">
            Run
          </th>
          <th scope="col" className="px-4 py-3">
            Hasil
          </th>
          <th scope="col" className="px-4 py-3 max-lg:hidden">
            Versi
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
        {data.kind === "ready" && data.runs.length === 0 && (
          <tr>
            <td
              colSpan={4}
              className="px-4 py-10 text-center text-[16px] font-semibold text-ink-muted"
            >
              {data.canRun
                ? "Belum ada run. Mulai dengan smoke: cepat, dan cukup untuk tahu ada yang rusak."
                : "Belum ada run."}
            </td>
          </tr>
        )}
        {data.kind === "ready" &&
          data.runs.map((run) => {
            const finished = run.status === "done";
            const failing = run.counts.fail + run.counts.infra;
            const problem = runErrorText(run.error);
            return (
              <tr
                key={run.id}
                className="border-b-2 border-line last:border-b-0 hover:bg-surface-alt max-md:flex max-md:flex-wrap max-md:gap-x-3 max-md:gap-y-1 max-md:px-4 max-md:py-3"
              >
                <th scope="row" className="px-4 py-3 font-normal max-md:w-full max-md:p-0">
                  <AppLink
                    href={runHref(run.id)}
                    className="block text-[16px] font-extrabold text-primary-ink underline-offset-4 hover:underline"
                  >
                    {KIND_LABEL[run.kind]} · {formatWhen(run.createdAt)}
                  </AppLink>
                  <span className="block text-[14px] font-semibold text-ink-muted">
                    {run.requestedBy ? `oleh ${run.requestedBy}` : "pemohon sudah dihapus"}
                    {runDuration(run) !== null && ` · ${runDuration(run)}`}
                  </span>
                </th>
                <td className="px-4 py-3 font-bold whitespace-nowrap tabular-nums max-md:p-0">
                  {finished ? (
                    <>
                      {run.counts.pass}/{run.counts.total} lolos
                      {failing > 0 && (
                        <span className="ml-2 font-extrabold text-oops-ink">
                          {failing} perlu dilihat
                        </span>
                      )}
                    </>
                  ) : (
                    <span className="text-ink-muted">—</span>
                  )}
                </td>
                <td className="px-4 py-3 font-mono text-[14px] font-semibold text-ink-muted max-lg:hidden">
                  {shortCommit(run.gitCommit) ?? "—"}
                </td>
                <td className="px-4 py-3 max-md:w-full max-md:p-0">
                  <span className="inline-flex items-center gap-2 font-bold whitespace-nowrap">
                    <span
                      aria-hidden="true"
                      className={cx("size-2.5 rounded-full", STATUS_DOT[run.status])}
                    />
                    {RUN_STATUS_LABEL[run.status]}
                    {run.timedOut && " · lewat batas waktu"}
                  </span>
                  {problem !== null && (
                    <span className="block text-[14px] font-semibold text-ink-muted">
                      {problem}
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
