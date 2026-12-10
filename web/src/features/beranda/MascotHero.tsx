import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import type { MascotAccessory } from "../../ui";
import { Mascot3dCanvas } from "../auth";
import { type HeroMood, REACTION_MS, reactionLine } from "./mascotMood";

/** Tracks the short greeting line shown when the student pokes the 3D mascot. */
function usePokeLine() {
  const [line, setLine] = useState<string | null>(null);
  const taps = useRef(0);
  const timer = useRef<number | null>(null);
  const clear = useCallback(() => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
  }, []);
  useEffect(() => clear, [clear]);
  const react = useCallback(() => {
    clear();
    setLine(reactionLine(taps.current));
    taps.current += 1;
    timer.current = window.setTimeout(() => setLine(null), REACTION_MS);
  }, [clear]);
  return { line, react };
}

/**
 * The interactive 3D mascot, the greeting and its speech bubble at the top of Beranda. `children`
 * (the quick question) sits under the greeting on wide screens and full width under the mascot on
 * phones, so the hero stays short there.
 */
export function MascotHero({
  name,
  level,
  levelTitle,
  streakShields = 0,
  mood,
  accessory,
  children,
}: {
  readonly name: string;
  readonly level?: number;
  readonly levelTitle?: string;
  readonly streakShields?: number;
  readonly mood: HeroMood;
  readonly accessory?: MascotAccessory;
  readonly children: ReactNode;
}) {
  const { line, react } = usePokeLine();
  return (
    <div className="grid grid-cols-[140px_minmax(0,1fr)] items-center gap-x-3 gap-y-4 sm:grid-cols-[224px_minmax(0,1fr)] sm:gap-x-8">
      <Mascot3dCanvas
        expression={mood.expression}
        {...(accessory === undefined ? {} : { accessory })}
        onPoke={react}
        label="Sapa maskot belajar.ai"
        className="size-[140px] sm:row-span-2 sm:size-[224px]"
      />
      <div className="flex min-w-0 flex-col gap-2.5 sm:self-end">
        {(level !== undefined || streakShields > 0) && (
          <div className="flex flex-wrap items-center gap-2">
            {level !== undefined && (
              <span className="inline-flex min-h-7 items-center rounded-full bg-hero-glow px-3 text-[13px] font-extrabold text-on-fill">
                Lv. {level}
                {levelTitle === undefined ? "" : ` · ${levelTitle}`}
              </span>
            )}
            {streakShields > 0 && (
              <span className="inline-flex min-h-7 items-center rounded-full bg-hero-glow px-3 text-[13px] font-extrabold text-hero-ink-soft">
                {streakShields} Perisai Runtunan
              </span>
            )}
          </div>
        )}
        <h1 className="m-0 font-display text-[26px] font-semibold leading-tight sm:text-[40px]">
          Halo, {name}!
        </h1>
        <p
          aria-live="polite"
          className="m-0 self-start rounded-[16px] rounded-tl-[4px] bg-surface px-3.5 py-2.5 text-[16px] font-bold text-ink sm:px-4 sm:text-[19px]"
        >
          {line ?? mood.line}
        </p>
      </div>
      <div className="col-span-2 flex min-w-0 flex-col gap-3 sm:col-span-1 sm:col-start-2 sm:self-start">
        {children}
      </div>
    </div>
  );
}
