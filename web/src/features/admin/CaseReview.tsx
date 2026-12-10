import { useId, useState } from "react";
import type { Result } from "../../contracts/result";
import { Button, cx, TextField } from "../../ui";
import { type EvalReview, type ReviewVerdict, VERDICT_LABEL } from "./eval";
import { formatWhen } from "./rules";

export type CaseReviewProps = {
  readonly caseId: string;
  readonly review: EvalReview | null;
  readonly onSave: (verdict: ReviewVerdict, note: string) => Promise<Result<EvalReview, string>>;
  readonly onClear: () => Promise<Result<null, string>>;
  readonly onChange: (review: EvalReview | null) => void;
};

const VERDICT_HELP: Readonly<Record<ReviewVerdict, string>> = {
  check_wrong: "Jawabannya sebenarnya bisa diterima. Dihitung lolos.",
  real_failure: "Jawabannya memang keliru. Perlu diperbaiki di engine.",
};

const NOTE_MAX = 1000;

/** A person's verdict on a failing case: the check misjudged it, or the failure is real. */
export function CaseReview({ caseId, review, onSave, onClear, onChange }: CaseReviewProps) {
  const [editing, setEditing] = useState(review === null);
  const [verdict, setVerdict] = useState<ReviewVerdict | null>(review?.verdict ?? null);
  const [note, setNote] = useState(review?.note ?? "");
  const [busy, setBusy] = useState<"save" | "clear" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const name = useId();

  const save = async () => {
    if (verdict === null) return;
    setBusy("save");
    setError(null);
    const r = await onSave(verdict, note.trim());
    setBusy(null);
    if (!r.ok) return setError(r.error);
    onChange(r.value);
    setEditing(false);
  };

  const clear = async () => {
    setBusy("clear");
    setError(null);
    const r = await onClear();
    setBusy(null);
    if (!r.ok) return setError(r.error);
    onChange(null);
    setVerdict(null);
    setNote("");
    setEditing(true);
  };

  if (!editing && review !== null) {
    return (
      <div className="flex flex-col gap-2">
        <p className="m-0 text-[15px] font-semibold text-ink-muted">
          <span className="font-extrabold text-ink">{VERDICT_LABEL[review.verdict]}</span>
          {review.reviewer ? ` · ditandai ${review.reviewer}` : ""} ·{" "}
          {formatWhen(review.reviewedAt)}
        </p>
        {review.note.length > 0 && (
          <p className="m-0 max-w-[68ch] text-[15px] leading-relaxed font-semibold">
            {review.note}
          </p>
        )}
        <div className="flex flex-wrap gap-2">
          <Button variant="ghost" onClick={() => setEditing(true)}>
            Ubah tanda
          </Button>
          <Button
            variant="ghost"
            loading={busy === "clear"}
            loadingLabel="Menghapus…"
            onClick={() => void clear()}
          >
            Hapus tanda
          </Button>
        </div>
        {error !== null && (
          <p role="alert" className="m-0 text-[15px] font-bold text-oops-ink">
            {error}
          </p>
        )}
      </div>
    );
  }

  return (
    <form
      className="flex max-w-[640px] flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <fieldset className="m-0 flex flex-col gap-2 border-0 p-0">
        <legend className="mb-2 p-0 text-[15px] font-extrabold text-ink-muted">
          Menurutmu, kasus {caseId} ini…
        </legend>
        {(["check_wrong", "real_failure"] as const).map((v) => (
          <label
            key={v}
            className={cx(
              "flex cursor-pointer items-start gap-3 rounded-chip border-2 px-4 py-3 has-[:focus-visible]:outline-3 has-[:focus-visible]:outline-primary",
              verdict === v
                ? "border-primary bg-primary-soft"
                : "border-line-strong hover:bg-surface-alt",
            )}
          >
            <input
              type="radio"
              name={name}
              value={v}
              checked={verdict === v}
              onChange={() => setVerdict(v)}
              className="mt-1 size-4 accent-primary"
            />
            <span className="flex flex-col">
              <span className="text-[16px] font-extrabold">{VERDICT_LABEL[v]}</span>
              <span className="text-[14px] font-semibold text-ink-muted">{VERDICT_HELP[v]}</span>
            </span>
          </label>
        ))}
      </fieldset>
      <TextField
        label="Catatan (boleh kosong)"
        value={note}
        maxLength={NOTE_MAX}
        onValueChange={setNote}
        placeholder="Mis. gambar memang tidak perlu untuk soal ini"
      />
      <div className="flex flex-wrap items-center gap-2">
        <Button
          type="submit"
          disabled={verdict === null}
          loading={busy === "save"}
          loadingLabel="Menyimpan…"
        >
          Simpan tanda
        </Button>
        {review !== null && (
          <Button variant="ghost" onClick={() => setEditing(false)}>
            Batal
          </Button>
        )}
      </div>
      {error !== null && (
        <p role="alert" className="m-0 text-[15px] font-bold text-oops-ink">
          {error}
        </p>
      )}
    </form>
  );
}
