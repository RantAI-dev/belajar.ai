import { type ReactNode, useState } from "react";
import {
  AppLink,
  BookIcon,
  ButtonLink,
  Card,
  ChatIcon,
  CheckSquareIcon,
  cx,
  type Mission,
  subjectOrDynamic,
} from "../../ui";
import { Mascot3dCanvas } from "../auth";
import { ActivitySection } from "./ActivitySection";
import { BadgesSection } from "./BadgesSection";
import { LevelHero } from "./LevelHero";
import { MasterySection } from "./MasterySection";
import { RhythmSection } from "./RhythmSection";
import type { ActivityRange, ProgresTab, ProgresView, SessionKind, SessionRow } from "./types";
import { WardrobeSection } from "./WardrobeSection";

export type ProgresScreenProps = {
  readonly view: ProgresView;
  readonly missions?: readonly Mission[];
  readonly dailySweepCompleted?: boolean;
  readonly busyRewardId?: string | null;
  readonly rewardFeedback?: { readonly kind: "ok" | "err"; readonly text: string } | null;
  readonly onRedeem?: (itemId: string) => void;
  readonly onEquip?: (accessory: string) => void;
};

const KIND_ICON: Readonly<Record<SessionKind, ReactNode>> = {
  practice: <CheckSquareIcon />,
  lesson: <BookIcon />,
  ask: <ChatIcon />,
};

function RecentSessions({ sessions }: { readonly sessions: readonly SessionRow[] }) {
  return (
    <Card as="section" aria-labelledby="sesi-title" className="flex flex-col gap-3">
      <h2 id="sesi-title" className="m-0 font-display text-[22px] font-semibold">
        Sesi terakhir
      </h2>
      {sessions.length === 0 ? (
        <p className="m-0 text-[16px] font-bold text-ink-muted">Belum ada sesi.</p>
      ) : (
        <ul className="m-0 flex list-none flex-col gap-2 p-0">
          {sessions.map((s) => {
            const subject = s.subjectId === null ? undefined : subjectOrDynamic(s.subjectId);
            return (
              <li key={`${s.kind}-${s.id}`}>
                <AppLink
                  href={s.href}
                  className="flex min-h-14 items-center gap-3 rounded-[16px] border-2 border-line px-3.5 py-2 text-ink hover:border-line-sky hover:bg-page"
                >
                  <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-primary-soft text-primary-strong">
                    {KIND_ICON[s.kind]}
                  </span>
                  <span className="flex min-w-0 flex-1 flex-col">
                    <span className="truncate text-[16px] font-extrabold">{s.title}</span>
                    <span className="text-[14px] font-bold text-ink-muted">
                      {s.kindLabel}
                      {subject === undefined ? "" : ` · ${subject.shortName}`} · {s.detail}
                    </span>
                  </span>
                  <span className="shrink-0 text-[14px] font-bold text-ink-faint">{s.when}</span>
                </AppLink>
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}

function EmptyProgres({ accessory }: { readonly accessory: ProgresView["equippedAccessory"] }) {
  return (
    <Card
      as="section"
      aria-labelledby="progres-kosong"
      className="flex flex-col items-center gap-4 py-8 text-center"
    >
      <Mascot3dCanvas expression="happy" accessory={accessory} size={136} />
      <h1 id="progres-kosong" className="m-0 font-display text-[28px] font-semibold">
        Petualanganmu baru dimulai!
      </h1>
      <p className="m-0 max-w-[480px] text-[17px] font-bold text-ink-muted">
        Kumpulkan bintang dari latihan, bab Belajar, dan misi harian untuk naik level dan membuka
        aksesoris maskotmu.
      </p>
      <div className="flex flex-wrap justify-center gap-3">
        <ButtonLink href="/latihan" variant="success">
          Mulai latihan
        </ButtonLink>
        <ButtonLink href="/belajar" variant="secondary">
          Pilih bab
        </ButtonLink>
      </div>
    </Card>
  );
}

/** Progres: explorer level, weekly rhythm, subject mastery map, badges, and mascot wardrobe. */
export function ProgresScreen({
  view,
  missions,
  dailySweepCompleted,
  busyRewardId = null,
  rewardFeedback = null,
  onRedeem,
  onEquip,
}: ProgresScreenProps) {
  const [tab, setTab] = useState<ProgresTab>("progres");
  const [range, setRange] = useState<ActivityRange>(7);
  const earnedBadges = view.badges.filter((b) => b.earned).length;

  const tabs: ReadonlyArray<{ readonly id: ProgresTab; readonly label: string }> = [
    { id: "progres", label: "Progres & Level" },
    { id: "lencana", label: `Lencana (${earnedBadges}/${view.badges.length})` },
    { id: "lemari", label: "Lemari Maskot" },
  ];

  return (
    <div className="flex flex-col gap-5">
      <div role="tablist" aria-label="Bagian Progres" className="flex flex-wrap gap-2">
        {tabs.map((t) => {
          const on = tab === t.id;
          return (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={on}
              onClick={() => setTab(t.id)}
              className={cx(
                "pressable inline-flex min-h-11 cursor-pointer items-center rounded-full border-2 px-4 text-[15px] font-extrabold",
                on
                  ? "border-primary bg-primary text-on-fill shadow-[0_3px_0_var(--color-primary-edge)]"
                  : "border-line-strong bg-surface text-ink-muted hover:border-line-sky hover:bg-page",
              )}
            >
              {t.label}
            </button>
          );
        })}
      </div>

      {tab === "progres" &&
        (view.isEmpty ? (
          <EmptyProgres accessory={view.equippedAccessory} />
        ) : (
          <div className="flex flex-col gap-5">
            <LevelHero
              level={view.level}
              accessory={view.equippedAccessory}
              cheer={view.cheer.week}
              onOpenWardrobe={() => setTab("lemari")}
            />
            <RhythmSection
              streakDays={view.streakDays}
              shields={view.shields}
              weeklyGoal={view.weeklyGoal}
              {...(missions === undefined ? {} : { missions })}
              {...(dailySweepCompleted === undefined ? {} : { dailySweepCompleted })}
            />
            <MasterySection subjects={view.subjects} />
            <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-[3fr_2fr]">
              <ActivitySection views={view.activity} range={range} onRangeChange={setRange} />
              <RecentSessions sessions={view.recent} />
            </div>
          </div>
        ))}

      {tab === "lencana" && <BadgesSection badges={view.badges} />}

      {tab === "lemari" && (
        <WardrobeSection
          walletStars={view.level.walletStars}
          lifetimeStars={view.level.lifetimeStars}
          shields={view.shields}
          maxShields={view.maxShields}
          equippedAccessory={view.equippedAccessory}
          items={view.shopItems}
          busyItemId={busyRewardId}
          feedback={rewardFeedback}
          {...(onRedeem === undefined ? {} : { onRedeem })}
          {...(onEquip === undefined ? {} : { onEquip })}
        />
      )}
    </div>
  );
}
