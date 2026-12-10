import { useCallback, useEffect, useRef, useState } from "react";
import type { Result } from "../../contracts/result";
import {
  AppLink,
  ArrowLeftIcon,
  BangIcon,
  Card,
  CheckIcon,
  cx,
  ErrorState,
  LoadingState,
} from "../../ui";
import { CAPABILITY_LABEL, isCapability } from "./access";
import { CaseReview } from "./CaseReview";
import {
  CASE_STATUS_LABEL,
  type CaseChange,
  capabilityScores,
  changeOf,
  type EvalCase,
  type EvalReview,
  type EvalRunDetail,
  isActive,
  KIND_LABEL,
  type ReviewVerdict,
  RUN_STATUS_LABEL,
  runDuration,
  runErrorText,
  seconds,
  shortCommit,
  VERDICT_LABEL,
} from "./eval";
import { formatWhen } from "./rules";

export type EvalRunScreenProps = {
  readonly load: () => Promise<Result<EvalRunDetail, string>>;
  readonly review: (
    caseId: string,
    verdict: ReviewVerdict,
    note: string,
  ) => Promise<Result<EvalReview, string>>;
  readonly clearReview: (caseId: string) => Promise<Result<null, string>>;
  readonly backHref: string;
  readonly pollMs?: number;
};

type Data =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "ready"; readonly detail: EvalRunDetail };

const capabilityName = (c: string): string => (isCapability(c) ? CAPABILITY_LABEL[c] : c);

/** One run: the score per assistant, what changed since the last run, and every case to review. */
export function EvalRunScreen({
  load,
  review,
  clearReview,
  backHref,
  pollMs = 5000,
}: EvalRunScreenProps) {
  const [data, setData] = useState<Data>({ kind: "loading" });
  const [showAll, setShowAll] = useState(false);
  const request = useRef(0);

  const refresh = useCallback(
    async (quiet: boolean) => {
      const mine = ++request.current;
      if (!quiet) setData({ kind: "loading" });
      const r = await load();
      if (mine !== request.current) return;
      if (r.ok) setData({ kind: "ready", detail: r.value });
      else if (!quiet) setData({ kind: "failed", message: r.error });
    },
    [load],
  );

  useEffect(() => {
    void refresh(false);
  }, [refresh]);

  const active = data.kind === "ready" && isActive(data.detail.run);
  useEffect(() => {
    if (!active) return;
    const timer = window.setInterval(() => void refresh(true), pollMs);
    return () => window.clearInterval(timer);
  }, [active, refresh, pollMs]);

  const setReview = (caseId: string, next: EvalReview | null) =>
    setData((d) =>
      d.kind === "ready"
        ? {
            ...d,
            detail: {
              ...d.detail,
              cases: d.detail.cases.map((c) => (c.caseId === caseId ? { ...c, review: next } : c)),
            },
          }
        : d,
    );

  const back = (
    <AppLink
      href={backHref}
      className="inline-flex min-h-11 w-fit items-center gap-1.5 text-[15px] font-extrabold text-primary-ink underline-offset-4 hover:underline"
    >
      <ArrowLeftIcon size={18} />
      Semua run
    </AppLink>
  );

  if (data.kind !== "ready") {
    return (
      <div className="flex flex-col gap-4">
        {back}
        {data.kind === "loading" ? (
          <LoadingState text="Memuat hasil run…" />
        ) : (
          <Card>
            <ErrorState message={data.message} onRetry={() => void refresh(false)} />
          </Card>
        )}
      </div>
    );
  }

  const { run, cases } = data.detail;
  const attention = cases.filter((c) => c.status !== "pass");
  const shown = showAll ? cases : attention;
  const scores = capabilityScores(cases);
  const regressed = cases.filter((c) => changeOf(c) === "regressed").length;
  const fixed = cases.filter((c) => changeOf(c) === "fixed").length;
  const problem = runErrorText(run.error);
  const meta = [
    RUN_STATUS_LABEL[run.status],
    runDuration(run),
    run.requestedBy ? `oleh ${run.requestedBy}` : null,
    shortCommit(run.gitCommit) === null ? null : `commit ${shortCommit(run.gitCommit)}`,
    run.engineHost ? `engine ${run.engineHost}` : null,
  ].filter((part): part is string => part !== null);

  return (
    <div className="flex flex-col gap-5">
      {back}
      <div className="flex flex-col gap-1">
        <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">
          {KIND_LABEL[run.kind]} · {formatWhen(run.createdAt)}
        </h1>
        <p className="m-0 text-[15px] font-semibold text-ink-muted">{meta.join(" · ")}</p>
        {problem !== null && <p className="m-0 text-[15px] font-bold text-oops-ink">{problem}</p>}
        {run.timedOut && (
          <p className="m-0 text-[15px] font-bold text-oops-ink">
            Run melewati batas waktu; kasus sisanya dicatat sebagai gangguan.
          </p>
        )}
      </div>

      {isActive(run) ? (
        <Card>
          <LoadingState
            text={
              run.status === "running"
                ? "Run sedang berjalan. Halaman ini ikut diperbarui."
                : "Menunggu worker mengambil run ini…"
            }
          />
        </Card>
      ) : (
        cases.length > 0 && (
          <Card as="section" aria-label="Ringkasan" className="flex flex-wrap gap-x-10 gap-y-4">
            <dl className="m-0 flex flex-wrap gap-x-10 gap-y-4">
              {scores.map((s) => (
                <div key={s.capability} className="flex flex-col">
                  <dt className="text-[14px] font-extrabold text-ink-muted">
                    {capabilityName(s.capability)}
                  </dt>
                  <dd className="m-0 font-display text-[26px] leading-tight font-semibold tabular-nums">
                    {s.passed}/{s.total}
                  </dd>
                </div>
              ))}
              <div className="flex flex-col">
                <dt className="text-[14px] font-extrabold text-ink-muted">
                  Dibanding run sebelumnya
                </dt>
                <dd className="m-0 pt-1.5 text-[16px] font-bold">
                  {regressed === 0 && fixed === 0
                    ? "Tidak ada yang berubah"
                    : [
                        regressed > 0 ? `${regressed} baru gagal` : null,
                        fixed > 0 ? `${fixed} baru lolos` : null,
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                </dd>
              </div>
            </dl>
            <p className="m-0 basis-full text-[14px] font-semibold text-ink-muted">
              Kasus yang ditandai “{VERDICT_LABEL.check_wrong}” dihitung lolos.
            </p>
          </Card>
        )
      )}

      {cases.length > 0 && (
        <section aria-labelledby="kasus-title" className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <h2 id="kasus-title" className="m-0 font-display text-[22px] font-semibold">
              {showAll ? "Semua kasus" : "Perlu dilihat"}
            </h2>
            <fieldset className="m-0 flex gap-1 rounded-chip border-0 bg-surface-alt p-1">
              <legend className="sr-only">Tampilkan</legend>
              {[
                { all: false, label: `Perlu dilihat (${attention.length})` },
                { all: true, label: `Semua (${cases.length})` },
              ].map((opt) => (
                <button
                  key={opt.label}
                  type="button"
                  aria-pressed={showAll === opt.all}
                  onClick={() => setShowAll(opt.all)}
                  className={cx(
                    "min-h-10 rounded-chip px-3.5 text-[15px] font-extrabold",
                    showAll === opt.all
                      ? "bg-surface text-ink shadow-sm"
                      : "text-ink-muted hover:text-ink",
                  )}
                >
                  {opt.label}
                </button>
              ))}
            </fieldset>
          </div>
          <Card padded={false} className="overflow-hidden">
            {shown.length === 0 ? (
              <p className="m-0 px-5 py-10 text-center text-[16px] font-semibold text-ink-muted">
                Semua kasus lolos. Tidak ada yang perlu dilihat.
              </p>
            ) : (
              <ul className="m-0 list-none p-0">
                {shown.map((c) => (
                  <CaseRow
                    key={c.caseId}
                    item={c}
                    onSave={(verdict, note) => review(c.caseId, verdict, note)}
                    onClear={() => clearReview(c.caseId)}
                    onChange={(next) => setReview(c.caseId, next)}
                  />
                ))}
              </ul>
            )}
          </Card>
        </section>
      )}
    </div>
  );
}

const CHANGE_LABEL: Readonly<Record<CaseChange, string>> = {
  regressed: "Baru gagal",
  fixed: "Baru lolos",
};

const STATUS_TONE: Readonly<Record<EvalCase["status"], string>> = {
  pass: "text-success-ink",
  fail: "text-oops-ink",
  infra: "text-warm-ink",
};

type CaseRowProps = {
  readonly item: EvalCase;
  readonly onSave: (verdict: ReviewVerdict, note: string) => Promise<Result<EvalReview, string>>;
  readonly onClear: () => Promise<Result<null, string>>;
  readonly onChange: (review: EvalReview | null) => void;
};

function CaseRow({ item, onSave, onClear, onChange }: CaseRowProps) {
  const change = changeOf(item);
  const review = item.review ?? null;
  return (
    <li className="border-b-2 border-line last:border-b-0">
      <details className="group">
        <summary className="grid cursor-pointer list-none grid-cols-[1fr_auto] items-center gap-x-4 gap-y-1 px-5 py-4 hover:bg-surface-alt focus-visible:outline-3 focus-visible:outline-offset-[-3px] focus-visible:outline-primary sm:flex [&::-webkit-details-marker]:hidden">
          <span
            className={cx("shrink-0 text-[15px] font-extrabold sm:w-24", STATUS_TONE[item.status])}
          >
            {CASE_STATUS_LABEL[item.status]}
          </span>
          <span className="text-right text-[14px] font-semibold text-ink-muted tabular-nums sm:order-last sm:w-20">
            {seconds(item.elapsedMs)}
          </span>
          <span className="col-span-2 flex min-w-0 flex-col sm:flex-1">
            <span className="font-mono text-[15px] font-semibold break-all">{item.caseId}</span>
            <span className="text-[14px] font-semibold text-ink-muted">
              {capabilityName(item.capability)} · {item.category} · Kelas {item.grade}
            </span>
          </span>
          {(change !== null || review !== null) && (
            <span className="col-span-2 flex flex-wrap items-center gap-x-3 gap-y-1">
              {change !== null && (
                <span
                  className={cx(
                    "rounded-chip px-2.5 py-1 text-[14px] font-extrabold",
                    change === "regressed"
                      ? "bg-oops-soft text-oops-ink"
                      : "bg-success-soft text-success-ink",
                  )}
                >
                  {CHANGE_LABEL[change]}
                </span>
              )}
              {review !== null && (
                <span className="text-[14px] font-extrabold text-primary-ink">
                  {VERDICT_LABEL[review.verdict]}
                </span>
              )}
            </span>
          )}
        </summary>
        <div className="flex flex-col gap-4 px-5 pt-1 pb-5">
          {item.preview.length > 0 && (
            <blockquote className="m-0 max-w-[75ch] rounded-chip bg-surface-alt px-4 py-3 text-[15px] leading-relaxed font-semibold whitespace-pre-wrap">
              {item.preview}
            </blockquote>
          )}
          <ul className="m-0 flex list-none flex-col gap-1.5 p-0" aria-label="Pemeriksaan">
            {item.checks.map((check) => (
              <li key={check.name} className="flex items-start gap-2 text-[15px]">
                <span
                  className={cx(
                    "mt-0.5 shrink-0",
                    check.passed ? "text-success-ink" : "text-oops-ink",
                  )}
                >
                  {check.passed ? <CheckIcon size={18} /> : <BangIcon size={18} />}
                </span>
                <span className="sr-only">{check.passed ? "Lolos:" : "Gagal:"}</span>
                <span className="min-w-0">
                  <span className="font-mono font-semibold">{check.name}</span>
                  <span className="font-semibold text-ink-muted"> — {check.detail}</span>
                </span>
              </li>
            ))}
          </ul>
          {item.status === "fail" && (
            <CaseReview
              caseId={item.caseId}
              review={review}
              onSave={onSave}
              onClear={onClear}
              onChange={onChange}
            />
          )}
        </div>
      </details>
    </li>
  );
}
