import type { CSSProperties } from "react";
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  Button,
  Card,
  CheckIcon,
  ChoiceButton,
  choiceState,
  cx,
  letterAt,
  ProgressBar,
  paintFor,
  RichText,
  subjectOrDynamic,
} from "../../ui";
import type { QuizQuestion } from "./types";

export type QuizScreenProps = {
  readonly topic: string;
  readonly subjectId: string;
  readonly question: QuizQuestion;
  /** 0-based */
  readonly index: number;
  readonly total: number;
  readonly chosen: readonly string[];
  /** Per-question answered flags for the top number navigator. */
  readonly answeredIndices?: readonly boolean[];
  readonly onChoose: (optionId: string) => void;
  readonly onPrev: () => void;
  readonly onNext: () => void;
  readonly onJump?: (index: number) => void;
  readonly onFinish: () => void;
  /** Every question has a choice. */
  readonly canFinish: boolean;
  readonly submitting: boolean;
  readonly submitError: string | null;
};

function kindLabelOf(q: QuizQuestion): string {
  if (q.story !== undefined && q.kind === "multiple") return "Soal cerita · Benar lebih dari satu";
  if (q.story !== undefined) return "Soal cerita";
  return q.kind === "multiple" ? "Benar lebih dari satu" : "Pilihan ganda";
}

function hintOf(q: QuizQuestion): string {
  if (q.story !== undefined && q.kind === "multiple") {
    return "Baca ceritanya, lalu pilih semua jawaban yang benar!";
  }
  if (q.story !== undefined) return "Baca ceritanya dulu, lalu pilih 1 jawaban.";
  return q.kind === "multiple"
    ? "Pilih semua jawaban yang benar. Bisa lebih dari satu!"
    : "Pilih 1 jawaban yang benar.";
}

export function QuizScreen(p: QuizScreenProps) {
  const subject = subjectOrDynamic(p.subjectId);
  const paint = paintFor(subject.id);
  const isLast = p.index >= p.total - 1;
  const q = p.question;

  return (
    <div className="mx-auto flex w-full max-w-[760px] flex-col gap-5">
      {/* Focused quiz topbar with subject chip, progress, and clickable question pills */}
      <Card as="section" aria-label="Kemajuan latihan" className="flex flex-col gap-3 p-4 sm:p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2">
            <span
              className="inline-flex min-h-7 shrink-0 items-center rounded-full border-2 px-3 text-[13px] font-extrabold"
              style={{ background: paint.tint, borderColor: paint.edge, color: paint.ink }}
            >
              {subject.shortName}
            </span>
            <span className="truncate text-[15px] font-extrabold text-ink">{p.topic}</span>
          </div>
          <span className="shrink-0 font-display text-[17px] font-semibold text-ink-muted">
            Soal {p.index + 1} dari {p.total}
          </span>
        </div>

        {p.onJump !== undefined && p.total > 0 ? (
          <nav aria-label="Navigasi nomor soal" className="flex flex-wrap gap-1.5">
            {Array.from({ length: p.total }, (_, idx) => idx + 1).map((num) => {
              const i = num - 1;
              const current = i === p.index;
              const answered = p.answeredIndices?.[i] ?? false;
              return (
                <button
                  key={`soal-${num}`}
                  type="button"
                  aria-current={current ? "step" : undefined}
                  aria-label={`Soal ${num}${answered ? ", sudah dijawab" : ""}`}
                  onClick={() => p.onJump?.(i)}
                  className={cx(
                    "pressable inline-flex min-h-10 min-w-10 flex-1 cursor-pointer items-center justify-center gap-1 rounded-[12px] border-2 px-2 font-display text-[15px] font-semibold",
                    !current &&
                      answered &&
                      "border-success bg-success-soft text-success-ink hover:brightness-95",
                    !current &&
                      !answered &&
                      "border-line-strong bg-page text-ink-muted hover:border-line-sky",
                  )}
                  style={
                    current
                      ? ({
                          background: paint.color,
                          borderColor: paint.color,
                          color: "var(--color-on-fill)",
                          boxShadow: `0 2px 0 ${paint.solid}`,
                        } as CSSProperties)
                      : undefined
                  }
                >
                  {answered && !current && <CheckIcon size={14} />}
                  <span>{num}</span>
                </button>
              );
            })}
          </nav>
        ) : (
          <ProgressBar
            value={p.index + 1}
            max={p.total}
            label="Soal ke"
            valueText={`Soal ${p.index + 1} dari ${p.total}`}
            size="lg"
            color={paint.color}
          />
        )}
      </Card>

      {/* Question Card */}
      <Card as="section" aria-labelledby="soal-title" className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span
            className="text-[13px] font-black tracking-wide uppercase"
            style={{ color: paint.ink }}
          >
            Soal {p.index + 1} · {kindLabelOf(q)}
          </span>
          <span className="text-[14px] font-bold text-ink-faint">{hintOf(q)}</span>
        </div>

        {q.story !== undefined && (
          <div className="rounded-[18px] border-2 border-warm-line bg-warm px-4 py-3.5">
            <span className="text-[12px] font-black tracking-wide text-warm-ink uppercase">
              Cerita singkat
            </span>
            <p className="m-0 mt-1 text-[17px] font-semibold leading-relaxed text-warm-ink">
              <RichText text={q.story} />
            </p>
          </div>
        )}

        <h1 id="soal-title" className="m-0 font-display text-[24px] font-semibold leading-snug">
          <RichText text={q.prompt} />
        </h1>

        <fieldset className="m-0 flex min-w-0 flex-col gap-2.5 border-0 p-0">
          <legend className="sr-only">Pilihan jawaban</legend>
          {q.options.map((o, i) => (
            <ChoiceButton
              key={o.id}
              letter={letterAt(i)}
              text={o.text}
              multiple={q.kind === "multiple"}
              state={choiceState(o.id, p.chosen, null)}
              onChoose={() => p.onChoose(o.id)}
            />
          ))}
        </fieldset>
      </Card>

      {p.submitError !== null && (
        <p
          role="alert"
          className="m-0 rounded-[14px] border-2 border-oops-line bg-oops-soft px-4 py-3 text-[16px] font-bold text-oops-ink"
        >
          {p.submitError}
        </p>
      )}

      <div className="flex gap-3">
        {p.index > 0 && (
          <Button
            variant="secondary"
            onClick={p.onPrev}
            icon={<ArrowLeftIcon size={20} />}
            aria-label="Soal sebelumnya"
          >
            <span className="max-sm:sr-only">Sebelumnya</span>
          </Button>
        )}
        {isLast ? (
          <Button
            variant="success"
            size="lg"
            className="flex-1"
            disabled={!p.canFinish}
            loading={p.submitting}
            loadingLabel="Aku periksa jawabanmu…"
            onClick={p.onFinish}
          >
            Selesai, lihat hasilku
          </Button>
        ) : (
          <Button size="lg" className="flex-1" disabled={p.chosen.length === 0} onClick={p.onNext}>
            <span className="inline-flex items-center gap-2">
              Soal berikutnya
              <ArrowRightIcon size={20} />
            </span>
          </Button>
        )}
      </div>
    </div>
  );
}
