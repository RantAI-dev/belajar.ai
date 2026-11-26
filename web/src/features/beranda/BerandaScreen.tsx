import { type FormEvent, useState } from "react";
import {
  AppLink,
  ArrowRightIcon,
  BookIcon,
  Card,
  ChartIcon,
  CheckSquareIcon,
  MissionCard,
  SendIcon,
  StarIcon,
  Stepper,
  SubjectCard,
  subjectById,
  subjectPaint,
} from "../../ui";
import { LESSON_STEPS } from "../belajar";
import { MascotHero } from "./MascotHero";
import type { BerandaView, ContinueLesson } from "./types";

const DAILY_SWEEP_STARS = 15;

export type BerandaScreenProps = {
  readonly view: BerandaView;
  readonly onAsk: (question: string) => void;
  /** The quick question is on its way to Tanya. */
  readonly asking?: boolean;
  /** Why the quick question could not be sent. */
  readonly askError?: string;
};

function ContinueCard({ lesson }: { readonly lesson: ContinueLesson }) {
  const subject = subjectById(lesson.subjectId);
  if (subject === undefined) return null;
  const paint = subjectPaint(subject);
  const steps = Array.from(
    { length: lesson.totalSteps },
    (_, i) => LESSON_STEPS[i] ?? `Langkah ${i + 1}`,
  );
  return (
    <AppLink
      href={lesson.href}
      className="flex min-w-0 flex-1 basis-[300px] flex-col gap-4 rounded-card border-2 border-line bg-surface p-5 text-ink transition-colors hover:border-line-sky"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span
          className="inline-flex min-h-7 items-center rounded-full px-3 text-[13px] font-extrabold"
          style={{ background: paint.tint, color: paint.ink }}
        >
          {subject.shortName}
        </span>
        <span className="text-[13px] font-bold text-ink-faint">
          Langkah {lesson.step + 1} dari {lesson.totalSteps}
        </span>
      </div>
      <div className="flex flex-col gap-1">
        <span className="text-[13px] font-bold text-ink-muted">Lanjutkan bab terakhir</span>
        <span className="font-display text-[21px] font-semibold leading-snug text-ink">
          {lesson.chapterTitle}
        </span>
      </div>
      <Stepper
        steps={steps}
        current={lesson.step}
        color={paint.color}
        edge={paint.edge}
        ink={paint.ink}
      />
      <span className="mt-auto inline-flex items-center gap-1.5 text-[15px] font-extrabold text-primary-ink">
        Lanjut belajar
        <ArrowRightIcon size={16} />
      </span>
    </AppLink>
  );
}

function QuickStartCard() {
  return (
    <Card
      as="section"
      aria-labelledby="mulai-cepat-title"
      className="flex min-w-0 flex-1 basis-[300px] flex-col gap-3 p-5"
    >
      <div className="flex flex-col gap-0.5">
        <h2 id="mulai-cepat-title" className="m-0 font-display text-[20px] font-semibold">
          Mulai dari mana?
        </h2>
        <p className="m-0 text-[14px] font-semibold text-ink-muted">
          Pilih santai sesuai mood belajar hari ini.
        </p>
      </div>
      <div className="mt-auto flex flex-col gap-2">
        <AppLink
          href="/belajar"
          className="flex items-center gap-3 rounded-[14px] bg-surface-alt px-3.5 py-3 text-ink transition-colors hover:bg-primary-soft"
        >
          <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-primary-soft text-primary-ink">
            <BookIcon size={18} />
          </span>
          <span className="flex-1 text-[15px] font-extrabold">Belajar bab dari buku</span>
          <ArrowRightIcon size={16} className="shrink-0 text-ink-faint" />
        </AppLink>
        <AppLink
          href="/latihan"
          className="flex items-center gap-3 rounded-[14px] bg-surface-alt px-3.5 py-3 text-ink transition-colors hover:bg-primary-soft"
        >
          <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-warm text-star-ink">
            <CheckSquareIcon size={18} />
          </span>
          <span className="flex-1 text-[15px] font-extrabold">Latihan soal cepat</span>
          <ArrowRightIcon size={16} className="shrink-0 text-ink-faint" />
        </AppLink>
      </div>
    </Card>
  );
}

function ProgresStrip({ view }: { readonly view: BerandaView }) {
  return (
    <AppLink
      href="/progres"
      className="flex flex-wrap items-center justify-between gap-3 rounded-[20px] border-2 border-line bg-surface px-5 py-3.5 text-ink transition-colors hover:border-line-sky"
    >
      <span className="flex items-center gap-3">
        <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-primary-soft text-primary-ink">
          <ChartIcon size={20} />
        </span>
        <span className="flex flex-col">
          <span className="text-[16px] font-extrabold leading-snug text-ink">
            Progres & Lemari Maskot
          </span>
          <span className="flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[13px] font-bold text-ink-muted">
            <span>
              Lv. {view.level} {view.levelTitle}
            </span>
            <span aria-hidden="true">·</span>
            <span className="inline-flex items-center gap-0.5 text-star-ink">
              <StarIcon size={14} />
              {view.stars} bintang siap ditukar
            </span>
          </span>
        </span>
      </span>
      <span className="inline-flex items-center gap-1 text-[14px] font-extrabold text-primary-ink">
        Lihat
        <ArrowRightIcon size={16} />
      </span>
    </AppLink>
  );
}

export function BerandaScreen({ view, onAsk, asking = false, askError }: BerandaScreenProps) {
  const [question, setQuestion] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (question.trim().length > 0 && !asking) onAsk(question.trim());
  };
  return (
    <div className="flex flex-col gap-6">
      <section className="rounded-panel border-2 border-line bg-surface p-6 sm:p-8">
        <MascotHero
          name={view.studentName}
          level={view.level}
          levelTitle={view.levelTitle}
          streakShields={view.streakShields}
          mood={view.mood}
          {...(view.equippedAccessory === undefined ? {} : { accessory: view.equippedAccessory })}
        >
          <form
            onSubmit={submit}
            className="ring-within flex items-center gap-2 rounded-[18px] border-2 border-line-strong bg-page p-1.5 pl-4"
          >
            <label htmlFor="ask-home" className="sr-only">
              Mau tanya apa hari ini?
            </label>
            <input
              id="ask-home"
              type="text"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              placeholder="Tanya apa aja dari bukumu..."
              className="min-h-11 min-w-0 flex-1 border-0 bg-transparent text-[16px] font-semibold text-ink outline-none placeholder:text-ink-faint"
            />
            <button
              type="submit"
              disabled={asking}
              aria-busy={asking || undefined}
              className="pressable inline-flex min-h-11 shrink-0 cursor-pointer items-center gap-1.5 rounded-[13px] bg-primary px-4 text-[15px] font-extrabold text-on-fill hover:bg-primary-strong disabled:opacity-60"
            >
              <span>Tanya</span>
              <SendIcon size={17} />
            </button>
          </form>
          {askError !== undefined && (
            <p
              role="alert"
              className="m-0 rounded-[12px] bg-oops-soft px-3.5 py-2 text-[14px] font-bold text-oops-ink"
            >
              {askError}
            </p>
          )}
        </MascotHero>
      </section>

      <div className="flex flex-wrap items-stretch gap-5">
        {view.continueLesson !== null ? (
          <ContinueCard lesson={view.continueLesson} />
        ) : (
          <QuickStartCard />
        )}
        <div className="min-w-0 flex-1 basis-[300px]">
          <MissionCard
            missions={view.missions}
            sweepBonus={{ completed: view.dailySweepCompleted, stars: DAILY_SWEEP_STARS }}
          />
        </div>
      </div>

      <ProgresStrip view={view} />

      <section aria-labelledby="mapel-title" className="flex flex-col gap-3 pt-1">
        <h2 id="mapel-title" className="m-0 font-display text-[21px] font-semibold">
          Pilih mapel
        </h2>
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-[repeat(auto-fill,minmax(170px,1fr))] sm:gap-4">
          {view.subjects.map((s) => {
            const subject = subjectById(s.subjectId);
            if (subject === undefined) return null;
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
