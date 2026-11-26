import type { ReactNode } from "react";
import {
  BookIcon,
  Card,
  ChatIcon,
  CheckIcon,
  CheckSquareIcon,
  cx,
  FlameIcon,
  ProgressBar,
  StarIcon,
  TrendUpIcon,
} from "../../ui";
import type { BadgeView } from "./types";

function BadgeGlyph({ id }: { readonly id: string }): ReactNode {
  switch (id) {
    case "comeback":
      return <TrendUpIcon size={26} />;
    case "perfect_set":
      return <StarIcon size={26} />;
    case "curious":
      return <ChatIcon size={26} />;
    case "streak_7":
      return <FlameIcon size={26} />;
    case "daily_sweep":
      return <CheckSquareIcon size={26} />;
    default:
      return <BookIcon size={26} />;
  }
}

export function BadgesSection({ badges }: { readonly badges: readonly BadgeView[] }) {
  const earnedCount = badges.filter((b) => b.earned).length;
  return (
    <Card as="section" aria-labelledby="lencana-title" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-col gap-0.5">
          <h2 id="lencana-title" className="m-0 font-display text-[24px] font-semibold">
            Koleksi Lencana
          </h2>
          <p className="m-0 text-[15px] font-bold text-ink-muted">
            Merayakan kebiasaan belajar dan usaha bangkit lagi — bukan cuma nilai tinggi.
          </p>
        </div>
        <span className="inline-flex min-h-9 items-center rounded-full border-2 border-warm-line bg-warm px-3.5 text-[14px] font-extrabold text-warm-ink">
          {earnedCount} dari {badges.length} terbuka
        </span>
      </div>

      <ul className="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2 lg:grid-cols-3">
        {badges.map((b) => (
          <li
            key={b.id}
            className={cx(
              "flex flex-col items-center gap-2.5 rounded-[20px] border-2 p-4 text-center",
              b.earned
                ? "border-warm-line bg-surface shadow-[0_3px_0_var(--color-line)]"
                : "border-line bg-surface-alt opacity-85",
            )}
          >
            <span
              className={cx(
                "flex size-14 items-center justify-center rounded-[16px] border-2",
                b.earned
                  ? "border-warm-line bg-warm text-warm-ink"
                  : "border-line-strong bg-page text-ink-faint",
              )}
            >
              <BadgeGlyph id={b.id} />
            </span>
            <h3 className="m-0 font-display text-[19px] font-semibold leading-tight text-ink">
              {b.title}
            </h3>
            <p className="m-0 text-[14px] font-bold leading-snug text-ink-muted">{b.description}</p>
            {b.earned ? (
              <span className="mt-auto inline-flex min-h-8 items-center gap-1 rounded-full border-2 border-success bg-success-soft px-3 text-[13px] font-extrabold text-success-ink">
                <CheckIcon size={14} />
                <span>Terbuka</span>
              </span>
            ) : (
              <div className="mt-auto flex w-full flex-col gap-1.5">
                <ProgressBar
                  value={b.current}
                  max={b.target}
                  label={`Kemajuan lencana ${b.title}`}
                  valueText={`${b.current} dari ${b.target}`}
                  color="var(--color-primary)"
                />
                <span className="text-[13px] font-extrabold text-primary-ink">
                  {b.current} / {b.target}
                </span>
              </div>
            )}
          </li>
        ))}
      </ul>
    </Card>
  );
}
