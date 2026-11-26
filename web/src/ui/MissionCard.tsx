import { Card } from "./Card";
import { CheckIcon, StarIcon } from "./icons";
import { AppLink } from "./link";

export type Mission = {
  readonly id: string;
  readonly text: string;
  readonly done: boolean;
  readonly stars: number;
  readonly href: string;
};

export type SweepBonus = {
  readonly completed: boolean;
  readonly stars: number;
};

/** "Misi hari ini": a calm, compact list of today's goals with the stars each one earns. */
export function MissionCard({
  title = "Misi hari ini",
  missions,
  sweepBonus,
}: {
  readonly title?: string;
  readonly missions: readonly Mission[];
  readonly sweepBonus?: SweepBonus;
}) {
  const done = missions.filter((m) => m.done).length;
  return (
    <Card
      as="section"
      aria-labelledby="misi-title"
      className="flex h-full min-w-0 flex-col gap-3 p-5"
    >
      <div className="flex items-center justify-between gap-2.5">
        <h2 id="misi-title" className="m-0 font-display text-[20px] font-semibold">
          {title}
        </h2>
        <span className="text-[14px] font-extrabold text-ink-muted">
          {done}/{missions.length}
        </span>
      </div>
      <ul className="m-0 flex list-none flex-col gap-1.5 p-0">
        {missions.map((m) => (
          <li key={m.id}>
            <AppLink
              href={m.href}
              className={`flex min-h-[48px] items-center gap-3 rounded-[14px] px-3 text-ink transition-colors ${m.done ? "bg-success-soft" : "hover:bg-surface-alt"}`}
            >
              <span
                aria-hidden="true"
                className={`flex size-6 shrink-0 items-center justify-center rounded-full border-2 ${m.done ? "border-success bg-success text-on-fill" : "border-line-dashed bg-surface"}`}
              >
                {m.done && <CheckIcon size={13} />}
              </span>
              <span
                className={`flex-1 text-[15px] font-bold ${m.done ? "text-ink-muted line-through" : "text-ink"}`}
              >
                {m.text}
                {m.done && <span className="sr-only"> (selesai)</span>}
              </span>
              <span className="inline-flex items-center gap-1 text-[14px] font-extrabold text-star-ink">
                <StarIcon size={14} />+{m.stars}
                <span className="sr-only"> bintang</span>
              </span>
            </AppLink>
          </li>
        ))}
      </ul>
      {sweepBonus !== undefined && missions.length > 0 && (
        <div
          className={`mt-auto flex items-center justify-between gap-2 border-t border-line pt-3 text-[13px] font-bold ${
            sweepBonus.completed ? "text-success-ink" : "text-ink-muted"
          }`}
        >
          <span>
            {sweepBonus.completed ? "Sapu bersih selesai!" : "Sapu bersih semua misi hari ini"}
          </span>
          <span className="inline-flex shrink-0 items-center gap-1 font-extrabold text-star-ink">
            <StarIcon size={14} />+{sweepBonus.stars}
            <span className="sr-only"> bintang bonus</span>
          </span>
        </div>
      )}
    </Card>
  );
}
