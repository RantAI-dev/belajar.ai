import { ArrowRightIcon, Button, Mascot, type MascotAccessory, StarIcon } from "../../ui";
import type { LevelView } from "./types";

export function LevelHero({
  level,
  accessory,
  cheer,
  onOpenWardrobe,
}: {
  readonly level: LevelView;
  readonly accessory: MascotAccessory;
  readonly cheer: string;
  readonly onOpenWardrobe: () => void;
}) {
  return (
    <section
      aria-labelledby="progres-level-title"
      className="on-dark flex flex-wrap items-center gap-5 rounded-panel bg-hero p-5 text-on-fill sm:p-6"
    >
      <Mascot
        expression="happy"
        accessory={accessory}
        size={112}
        backdrop="var(--color-hero-glow)"
        inverse
        animate
        className="max-sm:size-24"
      />
      <div className="flex min-w-0 flex-1 basis-[260px] flex-col gap-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="inline-flex min-h-7 items-center gap-1.5 rounded-full bg-hero-glow px-3 text-[13px] font-extrabold text-on-fill">
            Lv. {level.level} · {level.title}
          </span>
          <span className="text-[13px] font-extrabold text-hero-ink-soft">
            Total {level.lifetimeStars} bintang dikumpulkan
          </span>
        </div>

        <h1
          id="progres-level-title"
          className="m-0 font-display text-[26px] font-semibold leading-tight sm:text-[30px]"
        >
          {level.nextLevel !== null
            ? `Tinggal ${level.starsToNext} bintang ke Lv. ${level.nextLevel}!`
            : "Kamu sudah di tingkat tertinggi!"}
        </h1>
        <p className="m-0 text-[15px] font-bold text-hero-ink-soft">{cheer}</p>

        <div className="flex flex-col gap-1.5">
          <div
            role="progressbar"
            aria-label="Kemajuan menuju level berikutnya"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={level.progressPercent}
            className="h-3 overflow-hidden rounded-full bg-hero-glow"
          >
            <div
              className="pressable h-full rounded-full bg-sun"
              style={{ width: `${level.progressPercent}%`, transitionProperty: "width" }}
            />
          </div>
          <div className="flex flex-wrap justify-between gap-2 text-[13px] font-extrabold text-hero-ink-soft">
            <span>
              Lv. {level.level} {level.title}
            </span>
            {level.nextLevel !== null &&
              level.nextTitle !== null &&
              level.nextThreshold !== null && (
                <span>
                  Lv. {level.nextLevel} {level.nextTitle} ({level.nextThreshold} bintang)
                </span>
              )}
          </div>
        </div>

        <div className="mt-1 flex flex-wrap items-center gap-2.5">
          <span className="inline-flex min-h-10 items-center gap-1.5 rounded-[14px] bg-surface px-3.5 text-[15px] font-extrabold text-ink">
            <StarIcon size={18} />
            <span>{level.walletStars} bintang siap ditukar</span>
          </span>
          <Button variant="sun" onClick={onOpenWardrobe}>
            <span className="inline-flex items-center gap-1.5">
              Tukar aksesoris maskot
              <ArrowRightIcon size={18} />
            </span>
          </Button>
        </div>
      </div>
    </section>
  );
}
