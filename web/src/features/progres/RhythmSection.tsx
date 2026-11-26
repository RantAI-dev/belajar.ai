import { AppLink, Card, CheckIcon, cx, FlameIcon, type Mission, StarIcon } from "../../ui";
import type { WeeklyGoalView } from "./types";

function ShieldIcon({ size = 16 }: { readonly size?: number }) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.4"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M12 2.5 4 5.5v6c0 5 3.4 8.6 8 10 4.6-1.4 8-5 8-10v-6z" />
    </svg>
  );
}

export function RhythmSection({
  streakDays,
  shields,
  weeklyGoal,
  missions,
  dailySweepCompleted,
}: {
  readonly streakDays: number;
  readonly shields: number;
  readonly weeklyGoal: WeeklyGoalView;
  readonly missions?: readonly Mission[];
  readonly dailySweepCompleted?: boolean;
}) {
  const doneMissions = missions?.filter((m) => m.done).length ?? 0;
  const totalMissions = missions?.length ?? 0;
  const swept =
    dailySweepCompleted === true || (totalMissions > 0 && doneMissions === totalMissions);

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
      {/* Weekly Rhythm + Streak Shield */}
      <Card as="section" aria-labelledby="runtunan-title" className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2
            id="runtunan-title"
            className="m-0 flex items-center gap-2 font-display text-[24px] font-semibold"
          >
            <FlameIcon size={26} />
            <span>{streakDays} hari berturut-turut</span>
          </h2>
          <span className="inline-flex min-h-8 items-center gap-1.5 rounded-full border-2 border-cite-line bg-cite-soft px-3 text-[13px] font-extrabold text-cite-strong">
            <ShieldIcon size={15} />
            <span>{shields} perisai aktif</span>
          </span>
        </div>

        <ol
          aria-label="Hari aktif minggu ini"
          className="m-0 grid list-none grid-cols-7 gap-1.5 p-0"
        >
          {weeklyGoal.days.map((d) => (
            <li key={d.on} className="flex flex-col items-center gap-1.5">
              <span
                aria-hidden="true"
                className={cx(
                  "flex size-10 items-center justify-center rounded-full border-2 text-[14px] font-extrabold",
                  d.isActive && d.isToday && "border-streak bg-streak text-on-fill",
                  d.isActive && !d.isToday && "border-success-edge bg-success text-on-fill",
                  !d.isActive && d.isShielded && "border-cite-line bg-cite-soft text-cite-strong",
                  !d.isActive && !d.isShielded && "border-line-strong bg-page text-ink-faint",
                )}
              >
                {d.isActive ? (
                  <CheckIcon size={18} />
                ) : d.isShielded ? (
                  <ShieldIcon size={16} />
                ) : (
                  "·"
                )}
              </span>
              <span
                className={cx(
                  "text-[12px]",
                  d.isToday ? "font-black text-ink" : "font-bold text-ink-faint",
                )}
              >
                {d.label}
                <span className="sr-only">
                  {" "}
                  ({d.isActive ? "aktif" : d.isShielded ? "dilindungi perisai" : "belum aktif"})
                </span>
              </span>
            </li>
          ))}
        </ol>

        <div
          className={cx(
            "flex flex-wrap items-center justify-between gap-2 rounded-[14px] border-2 px-3.5 py-2.5 text-[14px] font-extrabold",
            weeklyGoal.achieved
              ? "border-success bg-success-soft text-success-ink"
              : "border-warm-line bg-warm text-warm-ink",
          )}
        >
          <span>
            {weeklyGoal.achieved
              ? `Target ${weeklyGoal.targetDays} hari minggu ini tercapai!`
              : `${weeklyGoal.daysActive} dari ${weeklyGoal.targetDays} hari aktif minggu ini`}
          </span>
          <span className="inline-flex items-center gap-1">
            <StarIcon size={15} />+{weeklyGoal.bonusStars}
          </span>
        </div>
      </Card>

      {/* Daily Missions + Sapu Bersih Bonus */}
      {missions !== undefined && missions.length > 0 ? (
        <Card as="section" aria-labelledby="misi-progres-title" className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-2">
            <h2 id="misi-progres-title" className="m-0 font-display text-[22px] font-semibold">
              Misi hari ini
            </h2>
            <span className="text-[14px] font-extrabold text-primary-ink">
              {doneMissions}/{totalMissions} selesai
            </span>
          </div>
          <ul className="m-0 flex list-none flex-col gap-2 p-0">
            {missions.map((m) => (
              <li key={m.id}>
                <AppLink
                  href={m.href}
                  className={cx(
                    "flex min-h-12 items-center gap-3 rounded-[14px] border-2 px-3 py-2 text-ink",
                    m.done
                      ? "border-success bg-success-soft"
                      : "border-line bg-surface-alt hover:border-line-sky hover:bg-primary-soft",
                  )}
                >
                  <span
                    aria-hidden="true"
                    className={cx(
                      "flex size-7 shrink-0 items-center justify-center rounded-full border-2",
                      m.done
                        ? "border-success bg-success text-on-fill"
                        : "border-line-dashed bg-surface",
                    )}
                  >
                    {m.done && <CheckIcon size={14} />}
                  </span>
                  <span className="min-w-0 flex-1 truncate text-[15px] font-extrabold">
                    {m.text}
                  </span>
                  <span className="inline-flex shrink-0 items-center gap-1 text-[14px] font-extrabold text-star-ink">
                    <StarIcon size={15} />+{m.stars}
                  </span>
                </AppLink>
              </li>
            ))}
          </ul>
          <div
            className={cx(
              "flex flex-wrap items-center justify-between gap-2 rounded-[14px] border-2 px-3.5 py-2 text-[13px] font-extrabold",
              swept
                ? "border-success bg-success-soft text-success-ink"
                : "border-warm-line bg-warm text-warm-ink",
            )}
          >
            <span>
              {swept ? "Sapu Bersih tercapai hari ini!" : "Bonus Sapu Bersih (selesaikan 3/3 misi)"}
            </span>
            <span className="inline-flex items-center gap-1">
              <StarIcon size={14} />
              +15
            </span>
          </div>
        </Card>
      ) : (
        <Card as="section" className="flex flex-col justify-center gap-2">
          <h2 className="m-0 font-display text-[22px] font-semibold">Bonus usaha belajar</h2>
          <p className="m-0 text-[15px] font-bold text-ink-muted">
            Selesaikan 3 misi harian di Beranda untuk bonus Sapu Bersih (+15 bintang), atau naikkan
            penguasaan topik di Latihan untuk Bonus Bangkit (+10 bintang).
          </p>
        </Card>
      )}
    </div>
  );
}
