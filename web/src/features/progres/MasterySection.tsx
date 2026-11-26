import { type CSSProperties, useState } from "react";
import {
  AppLink,
  ButtonLink,
  Card,
  cx,
  MASTERY_LABEL,
  MasteryBadge,
  type MasteryLevel,
  ProgressBar,
  paintFor,
  StarRating,
  SubjectIcon,
} from "../../ui";
import { TrendTag } from "./TrendTag";
import type { SubjectBlock } from "./types";

const LEGEND: ReadonlyArray<{ readonly level: MasteryLevel; readonly meaning: string }> = [
  { level: "not_started", meaning: "belum ada soal yang dijawab" },
  { level: "learning", meaning: "di bawah 60% benar (10 soal terakhir)" },
  { level: "almost", meaning: "60%–79% benar" },
  { level: "mastered", meaning: "80% benar atau lebih, minimal 5 soal" },
];

/** Subject-colored mastery map: tap a subject card to inspect its topics and chapters. */
export function MasterySection({ subjects }: { readonly subjects: readonly SubjectBlock[] }) {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const active = subjects.find((s) => s.subjectId === selectedId) ?? subjects[0];

  return (
    <Card as="section" aria-labelledby="penguasaan-title" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="flex flex-col gap-0.5">
          <h2 id="penguasaan-title" className="m-0 font-display text-[22px] font-semibold">
            Peta Penguasaan Mapel
          </h2>
          <p className="m-0 text-[15px] font-bold text-ink-muted">
            Dihitung dari 10 soal terakhir per topik — perbaikanmu langsung terlihat!
          </p>
        </div>
        <span className="inline-flex min-h-8 items-center rounded-full border-2 border-success bg-success-soft px-3 text-[13px] font-extrabold text-success-ink">
          +10 bintang tiap naik tingkat
        </span>
      </div>

      {subjects.length === 0 || active === undefined ? (
        <p className="m-0 text-[16px] font-bold text-ink-muted">
          Belum ada mapel yang kamu latih. Semua topik masih {MASTERY_LABEL.not_started}.
        </p>
      ) : (
        <>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {subjects.map((s) => {
              const paint = paintFor(s.subjectId);
              const on = s.subjectId === active.subjectId;
              return (
                <button
                  key={s.subjectId}
                  type="button"
                  aria-pressed={on}
                  onClick={() => setSelectedId(s.subjectId)}
                  className={cx(
                    "pressable flex cursor-pointer flex-col gap-2.5 rounded-[18px] border-2 p-4 text-left text-ink",
                    !on && "opacity-90 hover:opacity-100",
                  )}
                  style={
                    {
                      background: paint.tint,
                      borderColor: on ? paint.color : paint.edge,
                      boxShadow: on ? `0 4px 0 ${paint.shadow}` : "none",
                    } as CSSProperties
                  }
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex min-w-0 items-center gap-2.5">
                      <SubjectIcon subjectId={s.subjectId} size={28} framed />
                      <span
                        className="truncate font-display text-[19px] font-semibold"
                        style={{ color: paint.ink }}
                      >
                        {s.name}
                      </span>
                    </span>
                    <span
                      className="shrink-0 font-display text-[18px] font-semibold"
                      style={{ color: paint.ink }}
                    >
                      {s.percent}%
                    </span>
                  </div>
                  <ProgressBar
                    value={s.percent}
                    max={100}
                    label={`Penguasaan ${s.name}`}
                    valueText={`${s.percent}% benar, ${MASTERY_LABEL[s.level]}`}
                    color={paint.color}
                  />
                  <span className="text-[13px] font-extrabold text-ink-muted">
                    {s.topics.length > 0
                      ? `${s.masteredCount} dari ${s.topics.length} topik dikuasai`
                      : s.lessonsLabel}
                  </span>
                </button>
              );
            })}
          </div>

          {/* Active subject detail */}
          <div className="flex flex-col gap-3 rounded-[18px] border-2 border-line bg-page p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="m-0 font-display text-[20px] font-semibold">{active.name}</h3>
                <MasteryBadge level={active.level} />
              </div>
              <span className="text-[14px] font-bold text-ink-muted">{active.lessonsLabel}</span>
            </div>

            {active.topics.length > 0 && (
              <ul className="m-0 flex list-none flex-col gap-2.5 p-0">
                {active.topics.map((t) => (
                  <li
                    key={t.topic}
                    className="flex flex-wrap items-center justify-between gap-3 rounded-[16px] border-2 border-line bg-surface p-3.5"
                  >
                    <div className="flex min-w-0 flex-1 basis-[220px] flex-col gap-1">
                      <span className="text-[16px] font-extrabold leading-snug text-ink">
                        {t.topic}
                      </span>
                      <div className="flex flex-wrap items-center gap-2 text-[13px] font-bold text-ink-muted">
                        <MasteryBadge level={t.level} className="min-h-7 px-2 text-[12px]" />
                        <span>{t.percent}% benar</span>
                        {t.needsRefresh && (
                          <span className="inline-flex min-h-7 items-center rounded-full border-2 border-cite-line bg-cite-soft px-2.5 text-[12px] font-extrabold text-cite-strong">
                            Perlu disegarkan
                          </span>
                        )}
                        <TrendTag trend={t.trend} label={t.trendLabel} detail={t.trendDetail} />
                      </div>
                      <span className="text-[13px] font-semibold text-ink-faint">
                        {t.encouragement}
                      </span>
                    </div>
                    <ButtonLink
                      href={t.practiceHref}
                      variant={t.level === "mastered" && !t.needsRefresh ? "secondary" : "success"}
                      aria-label={`Latih ${t.topic}`}
                      className="max-sm:w-full"
                    >
                      {t.needsRefresh
                        ? "Segarkan"
                        : t.level === "mastered"
                          ? "Latih lagi"
                          : "Latih sekarang"}
                    </ButtonLink>
                  </li>
                ))}
              </ul>
            )}

            {active.chapters.length > 0 && (
              <div className="flex flex-col gap-2 pt-1">
                <h4 className="m-0 text-[15px] font-extrabold text-ink-muted">
                  Bab yang kamu pelajari
                </h4>
                <ul className="m-0 flex list-none flex-col gap-2 p-0">
                  {active.chapters.map((c) => (
                    <li key={c.lessonId}>
                      <AppLink
                        href={c.href}
                        className="flex min-h-12 flex-wrap items-center justify-between gap-2 rounded-[14px] border-2 border-line bg-surface px-3.5 py-2 text-ink hover:border-line-sky"
                      >
                        <span className="font-bold">{c.title}</span>
                        <span className="flex items-center gap-2 text-[14px] font-bold text-ink-muted">
                          {c.status}
                          <StarRating value={c.stars} size={15} />
                        </span>
                      </AppLink>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        </>
      )}

      <details className="rounded-[16px] border-2 border-line bg-page px-4 py-2.5">
        <summary className="cursor-pointer text-[14px] font-extrabold text-primary-ink">
          Arti tingkat penguasaan
        </summary>
        <ul className="m-0 mt-2 flex list-none flex-col gap-2 p-0">
          {LEGEND.map((l) => (
            <li
              key={l.level}
              className="flex flex-wrap items-center gap-2 text-[14px] font-semibold"
            >
              <MasteryBadge level={l.level} />
              {l.meaning}
            </li>
          ))}
        </ul>
      </details>
    </Card>
  );
}
