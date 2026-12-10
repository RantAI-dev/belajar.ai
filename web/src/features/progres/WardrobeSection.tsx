import { Button, Card, CheckIcon, cx, type MascotAccessory, StarIcon } from "../../ui";
import { Mascot3dCanvas } from "../auth";
import type { ShopItemView } from "./types";

export type WardrobeSectionProps = {
  readonly walletStars: number;
  readonly lifetimeStars: number;
  readonly shields: number;
  readonly maxShields: number;
  readonly equippedAccessory: MascotAccessory;
  readonly items: readonly ShopItemView[];
  readonly busyItemId: string | null;
  readonly feedback: { readonly kind: "ok" | "err"; readonly text: string } | null;
  readonly onRedeem?: (itemId: string) => void;
  readonly onEquip?: (accessory: string) => void;
};

export function WardrobeSection({
  walletStars,
  lifetimeStars,
  shields,
  maxShields,
  equippedAccessory,
  items,
  busyItemId,
  feedback,
  onRedeem,
  onEquip,
}: WardrobeSectionProps) {
  const currentItem = items.find((i) => i.id === equippedAccessory);
  return (
    <Card as="section" aria-labelledby="lemari-title" className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-0.5">
          <h2 id="lemari-title" className="m-0 font-display text-[24px] font-semibold">
            Lemari Maskot &amp; Perisai
          </h2>
          <p className="m-0 text-[15px] font-bold text-ink-muted">
            Tukar bintangmu untuk gaya maskot atau perisai runtunan. Menukar bintang nggak akan
            menurunkan Levelmu (total {lifetimeStars} bintang tetap tersimpan).
          </p>
        </div>
        <span className="inline-flex min-h-10 items-center gap-1.5 rounded-full border-2 border-warm-line bg-warm px-4 text-[15px] font-extrabold text-star-ink">
          <StarIcon size={18} />
          <span>{walletStars} bintang tersedia</span>
        </span>
      </div>

      {feedback !== null && (
        <p
          role={feedback.kind === "err" ? "alert" : "status"}
          className={cx(
            "m-0 rounded-[14px] border-2 px-4 py-3 text-[15px] font-bold",
            feedback.kind === "ok"
              ? "border-success bg-success-soft text-success-ink"
              : "border-oops-line bg-oops-soft text-oops-ink",
          )}
        >
          {feedback.text}
        </p>
      )}

      <div className="grid grid-cols-1 items-start gap-5 md:grid-cols-[260px_minmax(0,1fr)]">
        <div className="flex flex-col items-center gap-3 rounded-[22px] border-2 border-line bg-page p-5 text-center">
          <Mascot3dCanvas
            expression="happy"
            accessory={equippedAccessory}
            size={168}
            label={`Pratinjau maskot 3D dengan ${currentItem?.name ?? "Topi Wisuda"}`}
          />
          <span className="font-display text-[20px] font-semibold text-ink">
            {currentItem?.name ?? "Topi Wisuda"}
          </span>
          <span className="text-[14px] font-bold text-ink-muted">
            Maskotmu tampil dengan gaya ini di Beranda dan Progres.
          </span>
        </div>

        <ul className="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2">
          {items.map((item) => {
            const busy = busyItemId === item.id;
            const isShield = item.kind === "shield";
            const shieldFull = isShield && shields >= maxShields;
            const canAfford = walletStars >= item.cost;

            return (
              <li
                key={item.id}
                className={cx(
                  "flex flex-col gap-3 rounded-[18px] border-2 p-4",
                  item.equipped
                    ? "border-primary bg-primary-soft shadow-[0_3px_0_var(--color-line-sky)]"
                    : "border-line bg-surface",
                )}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="flex min-w-0 flex-col gap-0.5">
                    <span className="font-display text-[18px] font-semibold leading-tight text-ink">
                      {item.name}
                    </span>
                    <span className="text-[13px] font-bold leading-snug text-ink-muted">
                      {item.description}
                    </span>
                  </div>
                  {isShield && (
                    <span className="shrink-0 rounded-full border-2 border-cite-line bg-cite-soft px-2.5 py-0.5 text-[12px] font-extrabold text-cite-strong">
                      {shields}/{maxShields}
                    </span>
                  )}
                </div>

                <div className="mt-auto">
                  {isShield ? (
                    <Button
                      variant={shieldFull ? "secondary" : "sun"}
                      block
                      disabled={shieldFull || !canAfford || busyItemId !== null}
                      loading={busy}
                      loadingLabel="Menukar…"
                      onClick={() => onRedeem?.(item.id)}
                    >
                      {shieldFull ? "Sudah maksimal" : `Tukar ${item.cost} bintang`}
                    </Button>
                  ) : item.equipped ? (
                    <Button variant="primary" block disabled icon={<CheckIcon size={18} />}>
                      Sedang dipakai
                    </Button>
                  ) : item.owned ? (
                    <Button
                      variant="secondary"
                      block
                      disabled={busyItemId !== null}
                      loading={busy}
                      loadingLabel="Memasang…"
                      onClick={() => onEquip?.(item.id)}
                    >
                      Pakai gaya ini
                    </Button>
                  ) : (
                    <Button
                      variant="sun"
                      block
                      disabled={!canAfford || busyItemId !== null}
                      loading={busy}
                      loadingLabel="Membuka…"
                      onClick={() => onRedeem?.(item.id)}
                    >
                      Buka ({item.cost} bintang)
                    </Button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      </div>
    </Card>
  );
}
