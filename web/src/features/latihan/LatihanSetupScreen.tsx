import { type CSSProperties, type FormEvent, type ReactNode, useState } from "react";
import {
  ArrowRightIcon,
  Button,
  Card,
  cx,
  MASTERY_LABEL,
  Mascot,
  MasteryBadge,
  ProgressBar,
  paintFor,
  SubjectIcon,
  subjectById,
  TextField,
} from "../../ui";
import { GeneratingStage } from "./GeneratingStage";
import type { ChapterItem, PracticeKind, SetupView } from "./types";

export type LatihanSetupScreenProps = {
  readonly view: SetupView;
  readonly onSubjectChange: (subjectId: string) => void;
  readonly onChapterChange: (chapterId: string) => void;
  readonly onKindChange: (kind: PracticeKind) => void;
  readonly onTopicChange: (topic: string) => void;
  readonly onCountChange: (count: number) => void;
  readonly onGenerate: () => void;
  readonly onCancelGenerate?: () => void;
};

function KindIcon({ kind }: { readonly kind: PracticeKind }): ReactNode {
  return (
    <svg
      aria-hidden="true"
      width={18}
      height={18}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.4"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {kind === "single" && (
        <>
          <circle cx="12" cy="12" r="9" />
          <path d="m9 12 2 2 4-4" />
        </>
      )}
      {kind === "multiple" && (
        <>
          <rect x="3" y="3" width="18" height="18" rx="4" />
          <path d="m8 12 2.5 2.5L16 9" />
        </>
      )}
      {kind === "story" && <path d="M4 5h16M4 10h16M4 15h10M4 20h7" />}
      {kind === "mixed" && <path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" />}
    </svg>
  );
}

const KINDS: ReadonlyArray<{
  readonly id: PracticeKind;
  readonly name: string;
  readonly desc: string;
}> = [
  { id: "single", name: "Pilihan ganda", desc: "Pilih 1 jawaban benar" },
  { id: "multiple", name: "Benar > 1", desc: "Bisa lebih dari 1 benar" },
  { id: "story", name: "Soal cerita", desc: "Soal dengan cerita pendek" },
  { id: "mixed", name: "Campuran", desc: "Semua jenis dicampur" },
];

const KIND_NAME: Readonly<Record<PracticeKind, string>> = {
  single: "Pilihan ganda",
  multiple: "Benar > 1",
  story: "Soal cerita",
  mixed: "Campuran",
};

function chaptersFromView(view: SetupView): readonly ChapterItem[] {
  if (view.chapterItems !== undefined) return view.chapterItems;
  return view.chapters.map((c, idx) => {
    const colon = c.label.indexOf(":");
    const title = colon >= 0 ? c.label.slice(colon + 1).trim() : c.label;
    const matched = view.mastery.find((m) => m.topic.toLowerCase() === title.toLowerCase()) ?? null;
    return { id: c.id, number: idx + 1, title, mastery: matched };
  });
}

function barColorOf(level: ChapterItem["mastery"]): string {
  if (level === null) return "var(--color-primary)";
  if (level.level === "mastered") return "var(--color-success)";
  if (level.level === "almost") return "var(--color-sun-edge)";
  return "var(--color-primary)";
}

export function LatihanSetupScreen(props: LatihanSetupScreenProps) {
  const {
    view,
    onSubjectChange,
    onChapterChange,
    onKindChange,
    onTopicChange,
    onCountChange,
    onGenerate,
    onCancelGenerate,
  } = props;
  const [customOpen, setCustomOpen] = useState(false);

  if (view.generation !== null) {
    const facts =
      view.funFacts !== undefined && view.funFacts.length > 0 ? view.funFacts : [view.funFact.text];
    return (
      <GeneratingStage
        subjectId={view.subjectId}
        topic={view.topic.trim() || (subjectById(view.subjectId)?.name ?? "Latihan")}
        generation={view.generation}
        facts={facts}
        {...(view.funFact.source === undefined ? {} : { factSource: view.funFact.source })}
        {...(onCancelGenerate === undefined ? {} : { onCancel: onCancelGenerate })}
      />
    );
  }

  const subject = subjectById(view.subjectId);
  const paint = paintFor(subject?.id);
  const chapters = chaptersFromView(view);
  const selectedChapter = chapters.find((c) => c.id === view.chapterId);
  const topicMatchesChapter =
    selectedChapter !== undefined &&
    selectedChapter.title.trim().toLowerCase() === view.topic.trim().toLowerCase();
  const showCustomInput =
    customOpen || chapters.length === 0 || (view.topic.trim() !== "" && !topicMatchesChapter);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (view.topic.trim() !== "") onGenerate();
  };

  return (
    <form onSubmit={submit} aria-labelledby="setup-title" className="flex flex-col gap-5">
      {/* Subject-tinted hero strip */}
      <section
        className="flex flex-wrap items-center gap-4 rounded-card border-2 p-4 sm:p-5"
        style={{ background: paint.tint, borderColor: paint.edge }}
      >
        <Mascot expression="happy" size={72} backdrop="var(--color-surface)" animate />
        <div className="flex min-w-0 flex-1 basis-[220px] flex-col gap-1">
          <h1
            id="setup-title"
            className="m-0 font-display text-[26px] font-semibold leading-tight sm:text-[30px]"
          >
            Siap latihan hari ini?
          </h1>
          <p className="m-0 text-[15px] font-bold leading-snug text-ink-muted sm:text-[16px]">
            Pilih mapel, bab, jenis soal, dan jumlah soal. Semua dibuat langsung dari buku
            pelajaranmu.
          </p>
        </div>
      </section>

      {view.error !== null && (
        <p
          role="alert"
          className="m-0 rounded-[16px] border-2 border-oops-line bg-oops-soft px-4 py-3 text-[16px] font-bold text-oops-ink"
        >
          {view.error}
        </p>
      )}

      {/* 1. Visual Subject Picker */}
      <fieldset className="m-0 flex min-w-0 flex-col gap-2.5 border-0 p-0">
        <legend className="mb-2.5 p-0 text-[13px] font-black tracking-wide text-ink-faint uppercase">
          1 · Pilih Mapel
        </legend>
        <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
          {view.subjects.map((item) => {
            const sub = subjectById(item.id);
            const p = paintFor(sub?.id);
            const on = view.subjectId === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-pressed={on}
                onClick={() => {
                  setCustomOpen(false);
                  onSubjectChange(item.id);
                }}
                className={cx(
                  "pressable flex min-h-14 cursor-pointer items-center gap-2.5 rounded-[16px] border-2 px-3 py-2 text-left text-ink",
                  !on && "border-line-strong bg-surface hover:border-line-sky hover:bg-surface-alt",
                )}
                style={
                  on
                    ? ({
                        background: p.tint,
                        borderColor: p.color,
                        boxShadow: `0 3px 0 ${p.shadow}`,
                      } as CSSProperties)
                    : undefined
                }
              >
                <span
                  className="flex size-9 shrink-0 items-center justify-center rounded-[10px]"
                  style={{ background: on ? "var(--color-surface)" : p.tint }}
                >
                  <SubjectIcon subjectId={item.id} size={22} />
                </span>
                <span className="min-w-0 truncate text-[14px] font-extrabold leading-tight sm:text-[15px]">
                  {sub?.shortName ?? item.label}
                </span>
              </button>
            );
          })}
        </div>
      </fieldset>

      {/* 2 & 3/4: Two-column builder */}
      <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-[1.15fr_1fr]">
        {/* Left: Chapters with integrated Mastery */}
        <Card as="section" aria-labelledby="bab-title" className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-2">
            <h2
              id="bab-title"
              className="m-0 text-[13px] font-black tracking-wide text-ink-faint uppercase"
            >
              2 · Pilih Bab
            </h2>
            <span className="text-[14px] font-extrabold" style={{ color: paint.ink }}>
              {subject?.name ?? "Mapel"}
            </span>
          </div>

          {chapters.length > 0 ? (
            <div className="flex flex-col gap-2">
              {chapters.map((chap) => {
                const active = topicMatchesChapter && chap.id === view.chapterId;
                const m = chap.mastery;
                return (
                  <button
                    key={chap.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => {
                      setCustomOpen(false);
                      onChapterChange(chap.id);
                    }}
                    className={cx(
                      "pressable flex w-full cursor-pointer flex-col gap-2 rounded-[16px] border-2 px-3.5 py-3 text-left text-ink",
                      !active &&
                        "border-line bg-surface hover:border-line-sky hover:bg-surface-alt",
                    )}
                    style={
                      active
                        ? ({
                            background: paint.tint,
                            borderColor: paint.color,
                            boxShadow: `0 3px 0 ${paint.shadow}`,
                          } as CSSProperties)
                        : undefined
                    }
                  >
                    <div className="flex items-start justify-between gap-2.5">
                      <div className="min-w-0 flex-1">
                        <span className="block text-[12px] font-black" style={{ color: paint.ink }}>
                          Bab {chap.number}
                        </span>
                        <span className="block text-[16px] font-extrabold leading-snug">
                          {chap.title}
                        </span>
                      </div>
                      {m !== null ? (
                        <MasteryBadge level={m.level} className="min-h-7 px-2.5 text-[12px]" />
                      ) : (
                        <span className="inline-flex min-h-7 shrink-0 items-center rounded-full border-2 border-line-strong bg-page px-2.5 text-[12px] font-extrabold text-ink-faint">
                          Baru
                        </span>
                      )}
                    </div>
                    {m !== null && m.percent > 0 && (
                      <div className="flex items-center gap-2.5">
                        <ProgressBar
                          value={m.percent}
                          max={100}
                          label={`Penguasaan ${chap.title}`}
                          valueText={`${m.percent}%, ${MASTERY_LABEL[m.level]}`}
                          color={barColorOf(m)}
                          className="flex-1"
                        />
                        <span
                          aria-hidden="true"
                          className="min-w-[34px] text-right text-[13px] font-extrabold text-ink-muted"
                        >
                          {m.percent}%
                        </span>
                      </div>
                    )}
                  </button>
                );
              })}
            </div>
          ) : (
            <p className="m-0 text-[14px] font-bold text-ink-muted">
              Belum ada daftar bab untuk mapel ini. Tulis topik yang mau kamu latih di bawah.
            </p>
          )}

          {chapters.length > 0 && (
            <button
              type="button"
              aria-expanded={showCustomInput}
              onClick={() => setCustomOpen((open) => !open)}
              className="pressable inline-flex min-h-11 w-full cursor-pointer items-center gap-2 rounded-[14px] border-2 border-dashed border-line-sky bg-transparent px-3.5 text-left text-[14px] font-extrabold text-primary-ink hover:bg-primary-soft"
            >
              <span>
                {showCustomInput ? "Sembunyikan topik khusus" : "Atau tulis topik khusus sendiri…"}
              </span>
            </button>
          )}

          {showCustomInput && (
            <TextField
              label="Topik khusus"
              hint="Misalnya bagian bab atau subtopik tertentu yang mau kamu latih."
              value={view.topic}
              maxLength={100}
              required
              onValueChange={onTopicChange}
            />
          )}
        </Card>

        {/* Right: Kind + Count */}
        <Card className="flex flex-col gap-5">
          <fieldset className="m-0 flex min-w-0 flex-col gap-2.5 border-0 p-0">
            <legend className="mb-2.5 p-0 text-[13px] font-black tracking-wide text-ink-faint uppercase">
              3 · Jenis Soal
            </legend>
            <div className="grid grid-cols-1 gap-2.5 min-[420px]:grid-cols-2">
              {KINDS.map((k) => {
                const on = view.kind === k.id;
                return (
                  <button
                    key={k.id}
                    type="button"
                    aria-pressed={on}
                    onClick={() => onKindChange(k.id)}
                    className={cx(
                      "pressable flex cursor-pointer flex-col items-start gap-1.5 rounded-[16px] border-2 p-3.5 text-left text-ink",
                      on
                        ? "border-primary bg-primary-soft shadow-[0_3px_0_var(--color-line-sky)]"
                        : "border-line-strong bg-surface hover:border-line-sky hover:bg-surface-alt",
                    )}
                  >
                    <span
                      className={cx(
                        "flex size-8 items-center justify-center rounded-[10px]",
                        on ? "bg-primary text-on-fill" : "bg-page text-ink-muted",
                      )}
                    >
                      <KindIcon kind={k.id} />
                    </span>
                    <span className="text-[16px] font-extrabold leading-tight">{k.name}</span>
                    <span className="text-[13px] font-semibold leading-snug text-ink-muted">
                      {k.desc}
                    </span>
                  </button>
                );
              })}
            </div>
          </fieldset>

          <fieldset className="m-0 flex min-w-0 flex-col gap-2.5 border-0 p-0">
            <legend className="mb-2.5 p-0 text-[13px] font-black tracking-wide text-ink-faint uppercase">
              4 · Berapa Soal?
            </legend>
            <div className="grid grid-cols-3 gap-2.5">
              {view.counts.map((n) => {
                const on = view.count === n;
                return (
                  <button
                    key={n}
                    type="button"
                    aria-pressed={on}
                    onClick={() => onCountChange(n)}
                    className={cx(
                      "pressable flex min-h-14 cursor-pointer items-center justify-center rounded-[16px] border-2 font-display text-[24px] font-semibold",
                      on
                        ? "border-primary bg-primary text-on-fill shadow-[0_4px_0_var(--color-primary-edge)]"
                        : "border-line-strong bg-surface text-ink hover:border-line-sky hover:bg-surface-alt",
                    )}
                  >
                    {n}
                    <span className="sr-only"> soal</span>
                  </button>
                );
              })}
            </div>
          </fieldset>
        </Card>
      </div>

      {/* Bottom Launch Summary Dock */}
      <div className="flex flex-wrap items-center justify-between gap-4 rounded-card border-2 border-line-sky bg-surface p-4 sm:px-5">
        <div className="flex min-w-0 flex-1 basis-[240px] flex-col gap-1">
          <div className="flex flex-wrap items-center gap-2 text-[14px] font-extrabold text-ink-muted">
            <span
              className="inline-flex min-h-6 items-center rounded-full border-2 px-2.5 text-[13px] font-extrabold"
              style={{ background: paint.tint, borderColor: paint.edge, color: paint.ink }}
            >
              {subject?.shortName ?? "Latihan"}
            </span>
            <span>
              {view.count} soal · {KIND_NAME[view.kind]}
            </span>
          </div>
          <span className="truncate font-display text-[20px] font-semibold leading-tight text-ink">
            {view.topic.trim() || "Pilih bab atau tulis topik dulu"}
          </span>
        </div>
        <Button
          type="submit"
          size="lg"
          disabled={view.topic.trim() === ""}
          className="max-sm:w-full"
        >
          <span className="inline-flex items-center gap-2">
            Buatkan soal
            <ArrowRightIcon size={20} />
          </span>
        </Button>
      </div>
    </form>
  );
}
