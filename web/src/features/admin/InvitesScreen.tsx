import { type FormEvent, useCallback, useEffect, useState } from "react";
import type { Result } from "../../contracts/result";
import { Button, Card, cx, ErrorState, FormAlert, TextField } from "../../ui";
import {
  INVITE_STATUS_LABEL,
  type IssuedInvite,
  inviteDetail,
  inviteText,
  inviteUrl,
  type TeacherInvite,
} from "./invites";
import { formatWhen } from "./rules";

export type InvitePage = {
  readonly data: readonly TeacherInvite[];
  readonly nextCursor: string | null;
};

export type InvitesScreenProps = {
  readonly load: (cursor: string | null) => Promise<Result<InvitePage, string>>;
  readonly create: (note: string) => Promise<Result<IssuedInvite, string>>;
  readonly revoke: (id: string) => Promise<Result<TeacherInvite, string>>;
  /** `https://…/daftar/guru`: where an invited teacher signs up. */
  readonly signupBase: string;
};

type Data =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | {
      readonly kind: "ready";
      readonly invites: readonly TeacherInvite[];
      readonly nextCursor: string | null;
    };

/** Teacher invitations: make one for a teacher, see which were used, revoke one sent by mistake. */
export function InvitesScreen({ load, create, revoke, signupBase }: InvitesScreenProps) {
  const [data, setData] = useState<Data>({ kind: "loading" });
  const [issued, setIssued] = useState<IssuedInvite | null>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [revoking, setRevoking] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [more, setMore] = useState(false);

  const refresh = useCallback(async () => {
    setData({ kind: "loading" });
    const r = await load(null);
    setData(
      r.ok
        ? { kind: "ready", invites: r.value.data, nextCursor: r.value.nextCursor }
        : { kind: "failed", message: r.error },
    );
  }, [load]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const loadMore = async () => {
    if (data.kind !== "ready" || data.nextCursor === null) return;
    setMore(true);
    const r = await load(data.nextCursor);
    setMore(false);
    if (!r.ok) return setActionError(r.error);
    setData({
      kind: "ready",
      invites: [...data.invites, ...r.value.data],
      nextCursor: r.value.nextCursor,
    });
  };

  const replace = (invite: TeacherInvite) =>
    setData((d) =>
      d.kind === "ready"
        ? { ...d, invites: d.invites.map((i) => (i.id === invite.id ? invite : i)) }
        : d,
    );

  const revokeNow = async (id: string) => {
    setRevoking(id);
    setActionError(null);
    const r = await revoke(id);
    setRevoking(null);
    setConfirming(null);
    if (!r.ok) return setActionError(r.error);
    replace(r.value);
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-1">
        <h1 className="m-0 font-display text-[30px] leading-tight font-semibold">Undangan guru</h1>
        <p className="m-0 max-w-[68ch] text-[16px] font-semibold text-ink-muted">
          Guru yang diundang membuat akunnya sendiri dengan kode ini. Satu kode untuk satu akun,
          berlaku 7 hari.
        </p>
      </div>
      {actionError !== null && <FormAlert tone="error">{actionError}</FormAlert>}
      <div className="grid items-start gap-5 lg:grid-cols-[minmax(0,1fr)_380px]">
        <Card as="section" padded={false} className="overflow-hidden" aria-label="Daftar undangan">
          {data.kind === "failed" ? (
            <ErrorState message={data.message} onRetry={() => void refresh()} />
          ) : data.kind === "loading" ? (
            <ul className="m-0 list-none p-0" aria-busy="true">
              {[0, 1, 2].map((i) => (
                <li key={i} className="border-b-2 border-line px-5 py-5 last:border-b-0">
                  <div className="h-5 w-1/2 animate-pulse rounded-chip bg-surface-alt motion-reduce:animate-none" />
                </li>
              ))}
            </ul>
          ) : data.invites.length === 0 ? (
            <p className="m-0 px-5 py-12 text-center text-[16px] font-semibold text-ink-muted">
              Belum ada undangan. Buat yang pertama di samping, lalu kirim kodenya ke gurunya.
            </p>
          ) : (
            <ul className="m-0 list-none p-0">
              {data.invites.map((invite) => (
                <li
                  key={invite.id}
                  className="flex flex-wrap items-center gap-x-6 gap-y-2 border-b-2 border-line px-5 py-4 last:border-b-0"
                >
                  <span className="flex min-w-0 flex-1 basis-[220px] flex-col">
                    <span
                      className={cx(
                        "text-[17px] font-extrabold",
                        invite.note === "" && "text-ink-muted",
                      )}
                    >
                      {invite.note === "" ? "Tanpa catatan" : invite.note}
                    </span>
                    <span className="text-[14px] font-semibold text-ink-muted">
                      {inviteDetail(invite)}
                    </span>
                  </span>
                  {confirming === invite.id ? (
                    <span className="flex w-full flex-wrap items-center gap-2 sm:w-auto">
                      <span className="mr-auto font-bold sm:mr-0">Cabut undangan ini?</span>
                      <Button
                        loading={revoking === invite.id}
                        loadingLabel="Mencabut…"
                        onClick={() => void revokeNow(invite.id)}
                      >
                        Ya, cabut
                      </Button>
                      <Button variant="ghost" onClick={() => setConfirming(null)}>
                        Batal
                      </Button>
                    </span>
                  ) : (
                    <span className="flex items-center gap-3">
                      <span
                        className={cx(
                          "inline-flex items-center gap-2 text-[15px] font-extrabold whitespace-nowrap",
                          invite.status !== "pending" &&
                            invite.status !== "used" &&
                            "text-ink-muted",
                        )}
                      >
                        <span
                          aria-hidden="true"
                          className={cx(
                            "size-2.5 rounded-full",
                            invite.status === "pending"
                              ? "bg-sun"
                              : invite.status === "used"
                                ? "bg-success"
                                : "bg-line-strong",
                          )}
                        />
                        {INVITE_STATUS_LABEL[invite.status]}
                      </span>
                      {invite.status === "pending" && (
                        <Button
                          variant="ghost"
                          aria-label={`Cabut undangan ${invite.note || "tanpa catatan"}`}
                          onClick={() => setConfirming(invite.id)}
                        >
                          Cabut
                        </Button>
                      )}
                    </span>
                  )}
                </li>
              ))}
            </ul>
          )}
          {data.kind === "ready" && data.nextCursor !== null && (
            <div className="border-t-2 border-line px-5 py-3">
              <Button
                variant="ghost"
                loading={more}
                loadingLabel="Memuat…"
                onClick={() => void loadMore()}
              >
                Muat lagi
              </Button>
            </div>
          )}
        </Card>
        <div className="lg:sticky lg:top-6">
          {issued !== null ? (
            <InviteSlip issued={issued} signupBase={signupBase} onDone={() => setIssued(null)} />
          ) : (
            <NewInviteCard
              create={create}
              onCreated={(made) => {
                setIssued(made);
                setData((d) =>
                  d.kind === "ready" ? { ...d, invites: [made.invite, ...d.invites] } : d,
                );
              }}
            />
          )}
        </div>
      </div>
    </div>
  );
}

function NewInviteCard({
  create,
  onCreated,
}: {
  readonly create: InvitesScreenProps["create"];
  readonly onCreated: (issued: IssuedInvite) => void;
}) {
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    const r = await create(note.trim());
    setBusy(false);
    if (!r.ok) return setError(r.error);
    setNote("");
    onCreated(r.value);
  };

  return (
    <Card
      as="form"
      onSubmit={(e) => void submit(e)}
      aria-labelledby="undangan-baru"
      className="flex flex-col gap-4"
    >
      <h2 id="undangan-baru" className="m-0 font-display text-[22px] font-semibold">
        Undang guru
      </h2>
      <TextField
        label="Untuk siapa (boleh kosong)"
        hint="Catatan untuk daftar ini saja, misalnya Bu Ani, SMPN 3."
        value={note}
        maxLength={120}
        onValueChange={setNote}
      />
      {error !== null && <FormAlert tone="error">{error}</FormAlert>}
      <Button type="submit" loading={busy} loadingLabel="Membuat…">
        Buat kode undangan
      </Button>
    </Card>
  );
}

function InviteSlip({
  issued,
  signupBase,
  onDone,
}: {
  readonly issued: IssuedInvite;
  readonly signupBase: string;
  readonly onDone: () => void;
}) {
  const [copied, setCopied] = useState<"idle" | "done" | "failed">("idle");
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(inviteText(signupBase, issued));
      setCopied("done");
    } catch {
      setCopied("failed");
    }
  };
  return (
    <Card as="section" tone="warm" className="flex flex-col gap-4" aria-labelledby="undangan-kode">
      <div className="flex flex-col gap-1">
        <h2 id="undangan-kode" className="m-0 font-display text-[22px] font-semibold">
          Kode undangan
        </h2>
        <p className="m-0 text-[15px] font-semibold text-warm-ink">
          Kode ini hanya tampil sekarang. Salin dan kirim ke gurunya sebelum menutup.
        </p>
      </div>
      <p className="m-0 font-mono text-[30px] leading-none font-bold tracking-[0.08em] whitespace-nowrap">
        {issued.code}
      </p>
      <p className="m-0 text-[16px] leading-relaxed font-semibold">
        Daftar di{" "}
        <span className="font-extrabold break-all">{inviteUrl(signupBase, issued.code)}</span>.
        Berlaku sampai {formatWhen(issued.invite.expiresAt)} WIB, untuk satu akun.
      </p>
      <div className="flex flex-wrap items-center gap-3">
        <Button variant="secondary" onClick={() => void copy()}>
          Salin teks
        </Button>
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
