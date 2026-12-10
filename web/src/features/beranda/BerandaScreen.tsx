import { type CSSProperties, type FormEvent, useState } from "react";
import {
  AppLink,
  ArrowRightIcon,
  BookIcon,
  Card,
  ChartIcon,
  CheckSquareIcon,
  FlameIcon,
  MissionCard,
  SendIcon,
  StarIcon,
  Stepper,
  SubjectCard,
  subjectOrDynamic,
  subjectPaint,
} from "../../ui";
import { LESSON_STEPS } from "../belajar";
import { MascotHero } from "./MascotHero";
import { TaskStrip } from "./TaskStrip";
import type { TaskItem } from "./tasks";
import type { BerandaView, ContinueLesson } from "./types";

const DAILY_SWEEP_STARS = 15;

const QUICK_PROMPTS: readonly string[] = [
  "Kenapa rel kereta diberi celah?",
  "Cara menghitung pecahan campuran",
  "Apa beda suhu dan kalor?",
];

export type BerandaScreenProps = {
  readonly view: BerandaView;
  readonly onAsk: (question: string) => void;
  /** The quick question is on its way to Tanya. */
  readonly asking?: boolean;
  /** Why the quick question could not be sent. */
  readonly askError?: string;
  /** Open assignments from the student's teachers, soonest first. */
  readonly tasks?: readonly TaskItem[];
};

function ContinueCard({ lesson }: { readonly lesson: ContinueLesson }) {
  const subject = subjectOrDynamic(lesson.subjectId);
  const paint = subjectPaint(subject);
  const steps = Array.from(
    { length: lesson.totalSteps },
    (_, i) => LESSON_STEPS[i] ?? `Langkah ${i + 1}`,
  );
  return (
    <AppLink
      href={lesson.href}
      className="tile flex min-w-0 flex-1 basis-[340px] flex-col gap-3.5 rounded-card border-2 p-5 text-ink sm:p-[22px]"
      style={
        {
          "--edge": paint.shadow,
          background: paint.tint,
          borderColor: paint.edge,
        } as CSSProperties
      }
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span
          className="inline-flex min-h-[30px] items-center rounded-full px-3 text-[14px] font-extrabold text-on-fill"
          style={{ background: paint.solid }}
        >
          {subject.shortName}
        </span>
        <span className="text-[13px] font-extrabold" style={{ color: paint.ink }}>
          Langkah {lesson.step + 1} dari {lesson.totalSteps}
        </span>
      </div>
      <span className="font-display text-[24px] font-semibold leading-tight">
        Lanjutkan petualangan: {lesson.chapterTitle}
      </span>
      <Stepper
        steps={steps}
        current={lesson.step}
        color={paint.color}
        edge={paint.edge}
        ink={paint.ink}
      />
      <span
        className="mt-auto inline-flex min-h-12 items-center gap-2 self-start rounded-[14px] px-[22px] text-[19px] font-extrabold text-on-fill"
        style={{ background: paint.color, boxShadow: `0 4px 0 ${paint.solid}` }}
      >
        Lanjut belajar
        <ArrowRightIcon size={18} />
      </span>
    </AppLink>
  );
}

function QuickStartCard() {
  return (
    <Card
      as="section"
      aria-labelledby="mulai-cepat-title"
      className="flex min-w-0 flex-1 basis-[340px] flex-col gap-3.5"
    >
      <div className="flex flex-col gap-1">
        <h2 id="mulai-cepat-title" className="m-0 font-display text-[22px] font-semibold">
          Mau belajar apa sekarang?
        </h2>
        <p className="m-0 text-[15px] font-bold text-ink-muted">
          Pilih jalur cepat buat mulai kumpulkan bintang hari ini.
        </p>
      </div>
      <div className="mt-auto flex flex-col gap-2.5">
        <AppLink
          href="/belajar"
          className="flex min-h-[68px] items-center gap-3.5 rounded-[16px] border-2 border-line bg-surface-alt px-4 py-3 text-ink hover:border-line-sky hover:bg-primary-soft"
        >
          <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-primary-soft text-primary-ink">
            <BookIcon size={20} />
          </span>
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="text-[17px] font-extrabold">Belajar bab dari buku</span>
            <span className="text-[14px] font-bold text-ink-muted">
              Penjelasan bertahap, cek pemahaman, lalu kuis singkat.
            </span>
          </span>
          <ArrowRightIcon size={18} className="shrink-0 text-primary-ink" />
        </AppLink>
        <AppLink
          href="/latihan"
          className="flex min-h-[68px] items-center gap-3.5 rounded-[16px] border-2 border-line bg-surface-alt px-4 py-3 text-ink hover:border-line-sky hover:bg-primary-soft"
        >
          <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-warm text-star-ink">
            <CheckSquareIcon size={20} />
          </span>
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="text-[17px] font-extrabold">Latihan soal cepat</span>
            <span className="text-[14px] font-bold text-ink-muted">
              Pilih mapel, bab, dan jumlah soal sesuai targetmu.
            </span>
          </span>
          <ArrowRightIcon size={18} className="shrink-0 text-primary-ink" />
        </AppLink>
      </div>
    </Card>
  );
}

function ProgresStrip({ view }: { readonly view: BerandaView }) {
  return (
    <AppLink
      href="/progres"
      className="tile flex flex-wrap items-center gap-4 rounded-card border-2 border-line-sky bg-primary-soft p-4 text-ink sm:p-5"
      style={{ "--edge": "var(--color-line-sky)" } as CSSProperties}
    >
      <span className="flex size-12 shrink-0 items-center justify-center rounded-full border-2 border-line-sky bg-surface text-primary-ink">
        <ChartIcon size={24} />
      </span>
      <span className="flex min-w-0 flex-1 basis-[240px] flex-col gap-1.5">
        <span className="flex flex-wrap items-center gap-2">
          <span className="font-display text-[22px] font-semibold leading-tight">
            Progres & Lemari Maskot
          </span>
          <span className="inline-flex min-h-6 items-center rounded-full bg-surface px-2.5 text-[13px] font-extrabold text-primary-ink">
            Lv. {view.level} · {view.levelTitle}
          </span>
        </span>
        <span className="flex flex-wrap items-center gap-2 text-[14px] font-extrabold">
          <span className="inline-flex min-h-7 items-center gap-1 rounded-full bg-warm px-2.5 text-star-ink">
            <StarIcon size={15} />
            {view.stars} bintang siap ditukar
          </span>
          <span className="inline-flex min-h-7 items-center gap-1 rounded-full bg-streak-soft px-2.5 text-streak-ink">
            <FlameIcon size={15} />
            Runtunan {view.streakDays} hari
            {view.streakShields > 0 ? ` · ${view.streakShields} perisai` : ""}
          </span>
        </span>
      </span>
      <span className="inline-flex min-h-10 items-center gap-1.5 rounded-[14px] border-2 border-line-sky bg-surface px-4 text-[15px] font-extrabold text-primary-ink">
        Lihat progres
        <ArrowRightIcon size={18} />
      </span>
    </AppLink>
  );
}

export function BerandaScreen({
  view,
  onAsk,
  asking = false,
  askError,
  tasks = [],
}: BerandaScreenProps) {
  const [question, setQuestion] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (question.trim().length > 0 && !asking) onAsk(question.trim());
  };
  return (
    <div className="flex flex-col gap-6">
      <section className="on-dark rounded-panel bg-hero p-5 text-on-fill sm:p-7">
        <MascotHero
          name={view.studentName}
          level={view.level}
          levelTitle={view.levelTitle}
          streakShields={view.streakShields}
          mood={view.mood}
          {...(view.equippedAccessory === undefined ? {} : { accessory: view.equippedAccessory })}
        >
          <form onSubmit={submit} className="flex flex-wrap gap-2.5">
            <label
              htmlFor="ask-home"
              className="basis-full font-display text-[20px] font-semibold leading-tight sm:text-[22px]"
            >
              Mau tahu apa hari ini?
            </label>
            <input
              id="ask-home"
              type="text"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              placeholder="Contoh: kenapa rel kereta diberi celah?"
              className="min-h-14 min-w-0 flex-1 basis-[240px] rounded-[16px] border-0 bg-surface px-5 text-[18px] font-semibold text-ink placeholder:text-ink-faint"
            />
            <button
              type="submit"
              disabled={asking}
              aria-busy={asking || undefined}
              className="pressable inline-flex min-h-14 cursor-pointer items-center gap-2 rounded-[16px] bg-sun px-[26px] text-[19px] font-extrabold text-sun-ink shadow-[0_4px_0_var(--color-sun-edge)] active:translate-y-[4px] active:shadow-none max-sm:w-full max-sm:justify-center"
            >
              Tanya
              <SendIcon size={18} />
            </button>
          </form>
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-[13px] font-extrabold text-hero-ink-soft">Coba tanya:</span>
            {QUICK_PROMPTS.map((prompt) => (
              <button
                key={prompt}
                type="button"
                disabled={asking}
                onClick={() => {
                  if (!asking) onAsk(prompt);
                }}
                className="pressable min-h-9 cursor-pointer rounded-full bg-hero-glow px-3.5 text-[14px] font-bold text-on-fill hover:bg-primary-strong disabled:opacity-60"
              >
                {prompt}
              </button>
            ))}
          </div>
          {askError !== undefined && (
            <p
              role="alert"
              className="m-0 rounded-[12px] bg-surface px-3.5 py-2 text-[16px] font-bold text-oops-ink"
            >
              {askError}
            </p>
          )}
        </MascotHero>
      </section>

      <TaskStrip tasks={tasks} />

      <div className="flex flex-wrap items-stretch gap-5">
        <div className="min-w-0 flex-1 basis-[340px]">
          <MissionCard
            missions={view.missions}
            sweepBonus={{ completed: view.dailySweepCompleted, stars: DAILY_SWEEP_STARS }}
          />
        </div>
        {view.continueLesson !== null ? (
          <ContinueCard lesson={view.continueLesson} />
        ) : (
          <QuickStartCard />
        )}
      </div>

      <ProgresStrip view={view} />

      <section aria-labelledby="mapel-title" className="flex flex-col gap-3.5">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h2 id="mapel-title" className="m-0 font-display text-[22px] font-semibold">
            Pilih mapel
          </h2>
          {view.subjects.length > 0 && (
            <span className="text-[14px] font-bold text-ink-muted">
              {view.subjects.length} mata pelajaran dari buku kelasmu
            </span>
          )}
        </div>
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-[repeat(auto-fill,minmax(170px,1fr))] sm:gap-4">
          {view.subjects.map((s) => {
            const subject = subjectOrDynamic(s.subjectId, s.name);
            return (
              <SubjectCard
                key={s.subjectId}
                subject={subject}
                href={s.href}
                progressLabel={s.progressLabel}
                progress={s.progress}
              />
            );
          })}
        </div>
      </section>
    </div>
  );
}
