import { useState } from "react";
import {
  ArrowRightIcon,
  BulbIcon,
  Button,
  Card,
  CheckIcon,
  cx,
  Mascot,
  ProgressBar,
  paintFor,
  subjectOrDynamic,
} from "../../ui";
import { generationSteps, generationText, slotsOf } from "./generation";
import type { Generation } from "./types";

export type GeneratingStageProps = {
  readonly subjectId: string;
  readonly topic: string;
  readonly generation: Generation;
  readonly facts: readonly string[];
  readonly factSource?: string;
  readonly onCancel?: () => void;
};

/** Focused waiting view while the server generates and checks a practice set. */
export function GeneratingStage({
  subjectId,
  topic,
  generation,
  facts,
  factSource,
  onCancel,
}: GeneratingStageProps) {
  const [factIndex, setFactIndex] = useState(0);
  const subject = subjectOrDynamic(subjectId);
  const paint = paintFor(subject.id);
  const text = generationText(generation);
  const steps = generationSteps(generation);
  const slots = slotsOf(generation);
  const finished = generation.stage === "ready";
  const currentFact = facts.length > 0 ? (facts[factIndex % facts.length] ?? "") : "";

  return (
    <div className="mx-auto flex w-full max-w-[680px] flex-col gap-5">
      <Card
        as="section"
        aria-label="Pembuatan soal"
        className="flex flex-col items-center gap-5 py-7 text-center sm:p-8"
      >
        <Mascot
          expression={finished ? "celebration" : "thinking"}
          size={104}
          backdrop={paint.tint}
          animate={!finished}
        />

        <div className="flex flex-col items-center gap-1.5" aria-live="polite">
          <span
            className="inline-flex min-h-7 items-center rounded-full border-2 px-3 text-[13px] font-extrabold"
            style={{ background: paint.tint, borderColor: paint.edge, color: paint.ink }}
          >
            {subject?.shortName ?? "Latihan"} · {topic}
          </span>
          <h1 className="m-0 font-display text-[26px] font-semibold leading-tight sm:text-[30px]">
            {text.headline}
          </h1>
          <p className="m-0 text-[16px] font-bold text-ink-muted">{text.detail}</p>
        </div>

        <ol
          aria-label="Tahap pembuatan soal"
          className="m-0 flex list-none flex-wrap items-center justify-center gap-2 p-0"
        >
          {steps.map((step) => (
            <li
              key={step.id}
              aria-current={step.state === "active" ? "step" : undefined}
              className={cx(
                "inline-flex min-h-9 items-center gap-1.5 rounded-full border-2 px-3.5 text-[14px] font-extrabold",
                step.state === "done" && "border-success bg-success-soft text-success-ink",
                step.state === "active" && "border-primary bg-primary-soft text-primary-ink",
                step.state === "pending" && "border-line-strong bg-page text-ink-faint",
              )}
            >
              {step.state === "done" && <CheckIcon size={16} />}
              <span>{step.label}</span>
            </li>
          ))}
        </ol>

        <div className="flex w-full max-w-[460px] flex-col gap-3">
          <div className="flex items-center gap-3">
            <ProgressBar
              value={generation.ready}
              max={generation.total}
              label="Soal yang sudah siap"
              valueText={`${generation.ready} dari ${generation.total} soal siap`}
              size="lg"
              color={paint.color}
              className="flex-1"
            />
            <span aria-hidden="true" className="font-display text-[22px] font-semibold">
              {generation.ready}/{generation.total}
            </span>
          </div>

          {slots.length > 0 && (
            <div aria-hidden="true" className="flex gap-2">
              {slots.map((slot) => {
                const isNext = !slot.done && slot.n === generation.ready + 1;
                return (
                  <span
                    key={slot.n}
                    className={cx(
                      "flex min-h-[52px] flex-1 items-center justify-center rounded-chip border-2 font-display text-[20px] font-semibold",
                      slot.done &&
                        "border-success bg-success-soft text-success-ink shadow-[0_3px_0_var(--color-success-edge)]",
                      isNext && "border-primary bg-primary-soft text-primary-ink",
                      !slot.done && !isNext && "border-line-strong bg-page text-ink-faint",
                    )}
                  >
                    {slot.done ? <CheckIcon size={22} /> : slot.n}
                  </span>
                );
              })}
            </div>
          )}
        </div>

        {onCancel !== undefined && !finished && (
          <Button variant="ghost" onClick={onCancel}>
            Ubah pengaturan
          </Button>
        )}
      </Card>

      {currentFact !== "" && (
        <aside
          aria-label="Tahukah kamu?"
          className="flex items-start gap-3.5 rounded-card border-2 border-warm-line bg-warm p-5"
        >
          <BulbIcon size={34} className="shrink-0" />
          <div className="flex min-w-0 flex-1 flex-col gap-1.5 text-warm-ink">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-display text-[20px] font-semibold">Tahukah kamu?</span>
              {facts.length > 1 && (
                <button
                  type="button"
                  onClick={() => setFactIndex((i) => i + 1)}
                  className="pressable inline-flex min-h-9 cursor-pointer items-center gap-1 rounded-full border-2 border-warm-line bg-surface px-3 text-[13px] font-extrabold text-warm-ink hover:bg-page"
                >
                  <span>Fakta lain</span>
                  <ArrowRightIcon size={14} />
                </button>
              )}
            </div>
            <p className="m-0 text-[16px] font-bold leading-relaxed">{currentFact}</p>
            {factSource !== undefined && (
              <span className="text-[14px] font-bold">{factSource}</span>
            )}
          </div>
        </aside>
      )}
    </div>
  );
}
