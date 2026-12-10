import { useState } from "react";
import {
  ArrowRightIcon,
  BangIcon,
  BookIcon,
  ButtonLink,
  Card,
  CheckIcon,
  ChoiceButton,
  choiceState,
  cx,
  letterAt,
  Mascot,
  RichText,
  StarRating,
  starsForScore,
} from "../../ui";
import { resultMood } from "./resultMood";
import { resultHeadline } from "./scoring";
import type { QuizResult, ReviewItem as Review } from "./types";

export type ResultScreenProps = {
  readonly result: QuizResult;
  /** A fresh set on the same topic. */
  readonly againHref: string;
  readonly studyHref: string;
};

export type ReviewFilter = "all" | "wrong" | "right";

export const filterReviewItems = (
  items: readonly Review[],
  filter: ReviewFilter,
): readonly { readonly item: Review; readonly no: number }[] =>
  items
    .map((item, idx) => ({ item, no: idx + 1 }))
    .filter(({ item }) => {
      if (filter === "wrong") return !item.isCorrect;
      if (filter === "right") return item.isCorrect;
      return true;
    });

function ReviewItem({
  item,
  no,
  open,
  onToggle,
}: {
  readonly item: Review;
  readonly no: number;
  readonly open: boolean;
  readonly onToggle: () => void;
}) {
  const q = item.question;
  const ok = item.isCorrect;
  const panelId = `review-${q.id}`;
  return (
    <article
      className={cx(
        "overflow-hidden rounded-[22px] border-2 bg-surface",
        ok ? "border-line" : "border-oops-line",
      )}
    >
      <h3 className="m-0">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={panelId}
          onClick={onToggle}
          className="flex min-h-16 w-full cursor-pointer items-center gap-3.5 border-0 bg-transparent px-[18px] py-3 text-left text-ink"
        >
          <span
            aria-hidden="true"
            className={cx(
              "flex size-9 shrink-0 items-center justify-center rounded-full font-display text-[18px] font-semibold text-on-fill",
              ok ? "bg-success-solid" : "bg-oops-solid",
            )}
          >
            {ok ? <CheckIcon size={20} /> : <BangIcon size={20} />}
          </span>
          <span className="flex-1 text-[17px] font-extrabold leading-snug">
            <span className="sr-only">{ok ? "Benar. " : "Belum tepat. "}</span>
            {no}. <RichText text={q.prompt} />
          </span>
          <span className="text-[15px] font-extrabold text-primary-ink">
            {open ? "Tutup" : "Lihat"}
          </span>
        </button>
      </h3>
      {open && (
        <div id={panelId} className="flex flex-col gap-3 px-[18px] pb-[18px] sm:pl-[68px]">
          {q.story !== undefined && (
            <div className="rounded-[14px] border-2 border-warm-line bg-warm px-3.5 py-2.5">
              <span className="text-[11px] font-black tracking-wide text-warm-ink uppercase">
                Cerita singkat
              </span>
              <p className="m-0 mt-0.5 text-[15px] font-semibold leading-relaxed text-warm-ink">
                <RichText text={q.story} />
              </p>
            </div>
          )}
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {q.options.map((o, i) => (
              <ChoiceButton
                key={o.id}
                letter={letterAt(i)}
                text={o.text}
                multiple={q.kind === "multiple"}
                state={choiceState(o.id, item.chosen, item.correct)}
                locked
              />
            ))}
          </div>
          <div className="flex flex-col gap-2 rounded-[16px] bg-page px-4 py-3.5">
            <span
              className={cx(
                "text-[17px] font-extrabold",
                ok ? "text-success-ink" : "text-oops-ink",
              )}
            >
              {ok ? "Benar!" : "Hampir benar!"}
            </span>
            <p className="m-0 text-[16px] font-semibold leading-relaxed">
              <RichText text={item.explanation} />
            </p>
            {item.source !== null &&
              (item.source.href !== undefined ? (
                <a
                  href={item.source.href}
                  target="_blank"
                  rel="noopener"
                  className="inline-flex min-h-10 items-center gap-2 self-start rounded-full border-2 border-cite-line bg-cite-soft px-3.5 text-[14px] font-extrabold text-cite-strong hover:brightness-95"
                >
                  <BookIcon size={16} />
                  <span>{item.source.label}</span>
                  <ArrowRightIcon size={15} />
                  <span className="sr-only"> (di tab baru)</span>
                </a>
              ) : (
                <span className="text-[15px] font-bold text-ink-muted">{item.source.label}</span>
              ))}
          </div>
        </div>
      )}
    </article>
  );
}

export function ResultScreen({ result, againHref, studyHref }: ResultScreenProps) {
  const { correct, total } = result;
  const wrong = Math.max(0, total - correct);
  const accuracy = total > 0 ? Math.round((correct / total) * 100) : 0;
  const mood = resultMood(correct, total);
  const celebrated = mood.expression === "celebration";

  const firstWrong = result.items.find((i) => !i.isCorrect)?.question.id;
  const [open, setOpen] = useState<ReadonlySet<string>>(
    new Set(firstWrong === undefined ? [] : [firstWrong]),
  );
  const [filter, setFilter] = useState<ReviewFilter>("all");

  const toggle = (id: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const wrongItems = result.items.filter((i) => !i.isCorrect).length;
  const rightItems = result.items.length - wrongItems;
  const showFilters = wrongItems > 0 && rightItems > 0;
  const visibleItems = filterReviewItems(result.items, showFilters ? filter : "all");

  return (
    <div className="mx-auto flex w-full max-w-[960px] flex-col gap-5">
      {/* Mood-adaptive result hero: green celebrate for >=2 stars, warm blue encourage below */}
      <section
        aria-labelledby="hasil-title"
        className={cx(
          "on-dark flex flex-wrap items-center gap-6 rounded-panel p-5 text-on-fill sm:p-7",
          celebrated ? "bg-celebrate" : "bg-hero",
        )}
      >
        <Mascot
          expression={mood.expression}
          size={116}
          backdrop={celebrated ? "var(--color-celebrate-glow)" : "var(--color-hero-glow)"}
          inverse
          animate
          className="max-sm:size-24"
        />
        <div className="flex min-w-0 flex-1 basis-[260px] flex-col gap-2.5">
          <h1
            id="hasil-title"
            className="m-0 font-display text-[32px] font-semibold leading-tight sm:text-[38px]"
          >
            {resultHeadline(correct, total)}
          </h1>
          {mood.cheer !== null && (
            <p className="m-0 text-[17px] font-bold leading-snug">{mood.cheer}</p>
          )}
          <StarRating
            value={starsForScore(correct, total)}
            size={38}
            emptyColor={celebrated ? "var(--color-celebrate-star-empty)" : "var(--color-hero-glow)"}
          />
          <span
            className={cx(
              "inline-flex min-h-9 items-center gap-1.5 self-start rounded-[12px] bg-surface px-3.5 text-[16px] font-extrabold",
              celebrated ? "text-success-ink" : "text-primary-ink",
            )}
          >
            {result.starsEarned > 0
              ? `+${result.starsEarned} bintang untukmu`
              : "Ayo coba lagi untuk dapat bintang"}
          </span>
        </div>
      </section>

      {/* Score breakdown & quick actions */}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <Card className="flex flex-col gap-1 p-4 sm:p-5">
          <span className="text-[13px] font-extrabold text-ink-faint">Ketepatan</span>
          <span className="font-display text-[28px] font-semibold leading-tight text-ink">
            {accuracy}%
          </span>
          <span className="text-[14px] font-bold text-ink-muted">
            {correct} benar · {wrong} belum tepat
          </span>
        </Card>
        <Card className="flex flex-col gap-1 p-4 sm:p-5">
          <span className="text-[13px] font-extrabold text-ink-faint">Bintang didapat</span>
          <span className="font-display text-[28px] font-semibold leading-tight text-ink">
            {result.starsEarned > 0 ? `+${result.starsEarned}` : "0"}
          </span>
          <span className="text-[14px] font-bold text-ink-muted">
            {celebrated ? "Pertahankan semangatmu!" : "Baca pembahasan lalu coba lagi"}
          </span>
        </Card>
        <Card className="flex flex-col justify-center gap-2 p-4 sm:p-5">
          <ButtonLink href={againHref} block>
            {correct < total ? "Latihan lagi topik ini" : "Latihan soal baru"}
          </ButtonLink>
          <ButtonLink href={studyHref} variant="secondary" block>
            Pelajari lagi bab ini
          </ButtonLink>
        </Card>
      </div>

      {/* Filterable review section */}
      <section aria-labelledby="review-title" className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center justify-between gap-2.5">
          <h2 id="review-title" className="m-0 font-display text-[24px] font-semibold">
            Yuk, lihat pembahasannya
          </h2>
          {showFilters && (
            <fieldset className="m-0 flex flex-wrap gap-2 border-0 p-0">
              <legend className="sr-only">Saring pembahasan</legend>
              {(
                [
                  { id: "all", label: `Semua (${result.items.length})` },
                  { id: "wrong", label: `Belum tepat (${wrongItems})` },
                  { id: "right", label: `Benar (${rightItems})` },
                ] as const
              ).map((tab) => {
                const active = filter === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => setFilter(tab.id)}
                    className={cx(
                      "pressable inline-flex min-h-10 cursor-pointer items-center rounded-full border-2 px-3.5 text-[14px] font-extrabold",
                      active
                        ? "border-primary bg-primary-soft text-primary-ink"
                        : "border-line-strong bg-surface text-ink-muted hover:border-line-sky",
                    )}
                  >
                    {tab.label}
                  </button>
                );
              })}
            </fieldset>
          )}
        </div>

        {visibleItems.map(({ item, no }) => (
          <ReviewItem
            key={item.question.id}
            item={item}
            no={no}
            open={open.has(item.question.id)}
            onToggle={() => toggle(item.question.id)}
          />
        ))}
      </section>
    </div>
  );
}
