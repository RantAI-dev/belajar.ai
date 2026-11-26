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
 * Calm Beranda hero: friendly greeting + quick ask on the left, interactive 3D slime from the
 * sign-in stage on the right (centered on phones).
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
    <div className="grid grid-cols-1 items-center gap-6 sm:grid-cols-[minmax(0,1fr)_220px] sm:gap-8">
      <div className="flex min-w-0 flex-col gap-4">
        <div className="flex flex-col gap-1.5">
          {(level !== undefined || streakShields > 0) && (
            <div className="flex flex-wrap items-center gap-2 text-[13px] font-extrabold">
              {level !== undefined && (
                <span className="text-primary-ink">
                  Lv. {level}
                  {levelTitle === undefined ? "" : ` · ${levelTitle}`}
                </span>
              )}
              {level !== undefined && streakShields > 0 && (
                <span aria-hidden="true" className="text-ink-faint">
                  ·
                </span>
              )}
              {streakShields > 0 && (
                <span className="text-ink-muted">{streakShields} perisai aktif</span>
              )}
            </div>
          )}
          <h1 className="m-0 font-display text-[32px] font-semibold leading-tight text-ink sm:text-[40px]">
            Halo, {name}!
          </h1>
          <p aria-live="polite" className="m-0 text-[16px] font-semibold text-ink-muted">
            {line ?? mood.line}
          </p>
        </div>
        {children}
      </div>

      <div className="flex justify-center sm:justify-end">
        <Mascot3dCanvas
          expression={mood.expression}
          {...(accessory === undefined ? {} : { accessory })}
          onPoke={react}
          size={216}
          label="Sapa maskot belajar.ai"
        />
      </div>
    </div>
  );
}
