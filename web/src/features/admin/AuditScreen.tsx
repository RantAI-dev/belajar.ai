import { useCallback, useEffect, useState } from "react";
import type { Result } from "../../contracts/result";
import { Button, Card, ErrorState } from "../../ui";
import { type AuditEntry, auditDetail, auditLabel, auditPerson, formatWhen } from "./rules";

export type AuditPage = {
  readonly data: readonly AuditEntry[];
  readonly nextCursor: string | null;
};

export type AuditScreenProps = {
  readonly load: (cursor: string | null) => Promise<Result<AuditPage, string>>;
};

type List =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | {
      readonly kind: "ready";
      readonly entries: readonly AuditEntry[];
      readonly next: string | null;
    };

/** Who changed which account, newest first. Superadmins only. */
export function AuditScreen({ load }: AuditScreenProps) {
  const [list, setList] = useState<List>({ kind: "loading" });
  const [more, setMore] = useState<"idle" | "loading" | "failed">("idle");

  const first = useCallback(async () => {
    setList({ kind: "loading" });
    const r = await load(null);
    setList(
      r.ok
        ? { kind: "ready", entries: r.value.data, next: r.value.nextCursor }
        : { kind: "failed", message: r.error },
    );
  }, [load]);

  useEffect(() => {
    void first();
  }, [first]);

  const loadMore = async () => {
    if (list.kind !== "ready" || list.next === null) return;
    setMore("loading");
    const r = await load(list.next);
    if (!r.ok) {
      setMore("failed");
      return;
    }
    setMore("idle");
    setList({
      kind: "ready",
      entries: [...list.entries, ...r.value.data],
      next: r.value.nextCursor,
    });
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-1">
        <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">Audit</h1>
        <p className="m-0 text-[16px] font-semibold text-ink-muted">
          Setiap perubahan akun dan akses engine tercatat di sini. Kode, kata sandi dan kunci API
          tidak pernah ikut tercatat.
        </p>
      </div>
      <Card padded={false} className="overflow-hidden">
        {list.kind === "failed" && (
          <ErrorState message={list.message} onRetry={() => void first()} />
        )}
        {list.kind === "loading" && (
          <ul aria-busy="true" className="m-0 list-none p-0">
            {[0, 1, 2, 3].map((i) => (
              <li key={i} className="border-b-2 border-line px-4 py-4 last:border-b-0">
                <div className="h-5 w-1/2 animate-pulse rounded-chip bg-surface-alt motion-reduce:animate-none" />
              </li>
            ))}
          </ul>
        )}
        {list.kind === "ready" && list.entries.length === 0 && (
          <p className="m-0 px-4 py-10 text-center text-[16px] font-semibold text-ink-muted">
            Belum ada catatan.
          </p>
        )}
        {list.kind === "ready" && list.entries.length > 0 && (
          <ol className="m-0 list-none p-0">
            {list.entries.map((e) => (
              <li
                key={e.id}
                className="grid gap-x-6 gap-y-1 border-b-2 border-line px-4 py-3 last:border-b-0 md:grid-cols-[180px_minmax(0,1fr)]"
              >
                <time
                  dateTime={e.createdAt}
                  className="text-[14px] font-bold whitespace-nowrap text-ink-muted tabular-nums"
                >
                  {formatWhen(e.createdAt)}
                </time>
                <div className="flex min-w-0 flex-col gap-0.5">
                  <span className="text-[16px] font-extrabold">{auditLabel(e.action)}</span>
                  <span className="text-[14px] font-semibold text-ink-muted">
                    oleh{" "}
                    <span title={e.actorId ?? undefined} className="font-bold text-ink">
                      {auditPerson(e.actorUsername, e.actorId)}
                    </span>
                    {e.targetUserId ? (
                      <>
                        {" "}
                        untuk{" "}
                        <span title={e.targetUserId} className="font-bold text-ink">
                          {auditPerson(e.targetUsername, e.targetUserId)}
                        </span>
                      </>
                    ) : null}
                  </span>
                  {auditDetail(e.detail).length > 0 && (
                    <span className="text-[14px] font-semibold break-words text-ink-muted">
                      {auditDetail(e.detail)}
                    </span>
                  )}
                </div>
              </li>
            ))}
          </ol>
        )}
        {list.kind === "ready" && list.next !== null && (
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
