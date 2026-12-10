import { useCallback, useEffect, useRef, useState } from "react";
import {
  cx,
  Mascot,
  type MascotAccessory,
  type MascotExpression,
  useReducedMotion,
} from "../../ui";
import { hasWebGL, type Live, newLive, poseInput } from "./mascot3d/live";
import { decidePose, GREETING, isSleeping, pokeReaction, WAKE } from "./mascot3d/pose";

const DEFAULT_LABEL = "Maskot belajar.ai. Klik atau tekan Enter untuk menyapa.";

const wants3d = (reduced: boolean): boolean => {
  if (reduced) return false;
  try {
    if (new URLSearchParams(window.location.search).get("maskot") === "2d") return false;
  } catch {
    return false;
  }
  return hasWebGL();
};

export type Mascot3dCanvasProps = {
  /** Shown on the SVG fallback before 3D loads or when WebGL / motion is unavailable. */
  readonly expression?: MascotExpression;
  /** Equipped wardrobe accessory shown on both the 3D mascot and the SVG fallback. */
  readonly accessory?: MascotAccessory;
  /** Called whenever the student clicks, taps, or activates the mascot. */
  readonly onPoke?: () => void;
  /** Optional fixed diameter in CSS pixels; omit to size responsively via `className`. */
  readonly size?: number;
  readonly label?: string;
  readonly className?: string;
};

/**
 * Reusable interactive 3D mascot canvas (the same procedural three.js slime as the sign-in stage):
 * follows the pointer, looks toward focused text inputs, waves on hover, jumps with sparkles on
 * poke, and naps when idle. Lazily loads three.js after first paint and falls back to the SVG
 * mascot on SSR, reduced motion, `?maskot=2d`, or missing WebGL.
 */
export function Mascot3dCanvas({
  expression: fallbackExpression = "happy",
  accessory,
  onPoke,
  size,
  label = DEFAULT_LABEL,
  className,
}: Mascot3dCanvasProps) {
  const reduced = useReducedMotion();
  const live = useRef<Live>(newLive(0));
  const host = useRef<HTMLDivElement>(null);
  const resolvedAccessory: MascotAccessory = accessory ?? "default";
  const accessoryRef = useRef<MascotAccessory>(resolvedAccessory);
  accessoryRef.current = resolvedAccessory;
  const setAccessoryRef = useRef<((next: MascotAccessory) => void) | null>(null);
  const lastAccessoryRef = useRef<MascotAccessory>(resolvedAccessory);
  const onPokeRef = useRef(onPoke);
  onPokeRef.current = onPoke;
  const [in3d, setIn3d] = useState(false);
  const [expression, setExpression] = useState<MascotExpression>(fallbackExpression);

  const poke = useCallback(() => {
    const l = live.current;
    const r = pokeReaction(poseInput(l, performance.now()), l.pokes);
    if (r !== null) {
      l.pokes += 1;
      l.reaction = r;
    }
    onPokeRef.current?.();
  }, []);

  useEffect(() => {
    const l = live.current;
    const now = performance.now();
    l.lastActivityAt = now;
    l.pointer = { x: window.innerWidth * 0.5, y: window.innerHeight * 0.4 };
    l.reaction = { pose: GREETING, at: now, ms: 1800 };
    const active = (e: Event) => {
      const t = performance.now();
      if (isSleeping(poseInput(l, t))) l.reaction = { pose: WAKE, at: t, ms: 900 };
      l.lastActivityAt = t;
      if (e instanceof PointerEvent) l.pointer = { x: e.clientX, y: e.clientY };
    };
    const kinds = ["pointermove", "pointerdown", "keydown", "wheel", "focusin"] as const;
    for (const k of kinds) window.addEventListener(k, active, { passive: true });
    return () => {
      for (const k of kinds) window.removeEventListener(k, active);
    };
  }, []);

  useEffect(() => {
    const el = host.current;
    if (el === null || !wants3d(reduced)) return;
    let gone = false;
    let dispose: (() => void) | null = null;
    void import("./mascot3d/scene")
      .then(({ mountMascotScene }) => {
        if (gone) return;
        const scene = mountMascotScene({
          container: el,
          live: live.current,
          onPoke: poke,
          label,
          accessory: accessoryRef.current,
        });
        if (scene === null) return;
        dispose = scene.dispose;
        setAccessoryRef.current = scene.setAccessory;
        setIn3d(true);
      })
      .catch(() => {});
    return () => {
      gone = true;
      setAccessoryRef.current = null;
      dispose?.();
      setIn3d(false);
    };
  }, [reduced, poke, label]);

  useEffect(() => {
    setAccessoryRef.current?.(resolvedAccessory);
    if (lastAccessoryRef.current !== resolvedAccessory) {
      lastAccessoryRef.current = resolvedAccessory;
      live.current.reaction = { pose: GREETING, at: performance.now(), ms: 1400 };
    }
  }, [resolvedAccessory]);

  useEffect(() => {
    if (in3d) return;
    setExpression(fallbackExpression);
    const tick = () => {
      const pose = decidePose(poseInput(live.current, performance.now()));
      setExpression(pose.expression === "happy" ? fallbackExpression : pose.expression);
    };
    const id = window.setInterval(tick, 250);
    return () => window.clearInterval(id);
  }, [in3d, fallbackExpression]);

  const svgSize = Math.round((size ?? 224) * 0.86);

  return (
    <div
      className={cx(
        "relative flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-(--color-mascot-backdrop)",
        size === undefined && "size-[216px]",
        className,
      )}
      {...(size === undefined ? {} : { style: { width: size, height: size } })}
    >
      {!in3d && (
        <Mascot
          expression={expression}
          {...(accessory === undefined ? {} : { accessory })}
          size={svgSize}
          animate
          interactive
          onActivate={poke}
          title={label}
          className="relative size-[86%]"
        />
      )}
      <div
        ref={host}
        className={cx(
          "absolute inset-0",
          !in3d && "pointer-events-none",
          "[&>canvas]:block [&>canvas]:size-full [&>canvas]:touch-none [&>canvas]:rounded-full [&>canvas]:outline-none [&>canvas:focus-visible]:shadow-[inset_0_0_0_3px_var(--focus)]",
        )}
      />
    </div>
  );
}
