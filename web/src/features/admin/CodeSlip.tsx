import { useState } from "react";
import { Button, Card } from "../../ui";
import "./admin.css";
import { formatWhen, type IssuedCode } from "./rules";

export type CodeSlipProps = {
  readonly issued: IssuedCode;
  /** The activation page, with the username filled in: `https://…/aktifkan?u=budi`. */
  readonly activateUrl: string;
  readonly onDone: () => void;
};

/**
 * The one moment a code is visible: the server keeps only its hash. Printed as a slip for a
 * student, or copied into a message for a teacher.
 */
export function CodeSlip({ issued, activateUrl, onDone }: CodeSlipProps) {
  const [copied, setCopied] = useState<"idle" | "done" | "failed">("idle");
  const reset = issued.purpose === "reset";
  const text = [
    `Nama pengguna: ${issued.username}`,
    `Kode: ${issued.code}`,
    `Buka ${activateUrl}, masukkan kode ini, lalu buat kata sandimu sendiri.`,
    `Berlaku sampai ${formatWhen(issued.expiresAt)} WIB.`,
  ].join("\n");

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied("done");
    } catch {
      setCopied("failed");
    }
  };

  return (
    <Card tone="warm" className="print-slip flex flex-col gap-4" aria-labelledby="slip-title">
      <div className="flex flex-col gap-1">
        <h2 id="slip-title" className="m-0 font-display text-[22px] font-semibold">
          {reset ? "Kode atur ulang kata sandi" : "Kartu akun baru"}
        </h2>
        <p className="m-0 text-[15px] font-semibold text-warm-ink print:hidden">
          Kode ini hanya tampil sekarang. Cetak atau salin sebelum menutup.
        </p>
      </div>
      <dl className="m-0 grid gap-x-6 gap-y-3 sm:grid-cols-[auto_1fr]">
        <dt className="text-[14px] font-extrabold text-warm-ink">Nama pengguna</dt>
        <dd className="m-0 text-[19px] font-extrabold">{issued.username}</dd>
        <dt className="text-[14px] font-extrabold text-warm-ink">Kode</dt>
        <dd className="m-0 font-mono text-[30px] leading-none font-bold tracking-[0.08em] whitespace-nowrap tabular-nums">
          {issued.code}
        </dd>
        <dt className="text-[14px] font-extrabold text-warm-ink">Berlaku sampai</dt>
        <dd className="m-0 text-[16px] font-bold">{formatWhen(issued.expiresAt)} WIB</dd>
      </dl>
      <p className="m-0 text-[16px] leading-relaxed font-semibold">
        Buka <span className="font-extrabold break-all">{activateUrl}</span>, masukkan kode ini,
        lalu buat kata sandimu sendiri.
      </p>
      <div className="flex flex-wrap items-center gap-3 print:hidden">
        <Button onClick={() => window.print()}>Cetak kartu</Button>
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
