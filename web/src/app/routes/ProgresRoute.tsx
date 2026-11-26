import { useEffect, useState } from "react";
import { api } from "../../contracts/client";
import { generalMessage } from "../../contracts/messages";
import { missionsFromDto } from "../../features/beranda";
import {
  applyRewardsState,
  ProgresScreen,
  type ProgressDto,
  progresView,
} from "../../features/progres";
import { ErrorState, LoadingState } from "../../ui";
import { useHome } from "../home";
import { useSubjectGrid } from "../subjects";

type Load =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly dto: ProgressDto }
  | { readonly status: "failed"; readonly message: string };

export function ProgresRoute() {
  const [load, setLoad] = useState<Load>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);
  const [busyRewardId, setBusyRewardId] = useState<string | null>(null);
  const [rewardFeedback, setRewardFeedback] = useState<{
    readonly kind: "ok" | "err";
    readonly text: string;
  } | null>(null);
  const { home, refresh: refreshHome } = useHome();
  // The lesson's own title can be a chat title; the chapters list has the real one.
  const { chapters } = useSubjectGrid();

  useEffect(() => {
    void attempt;
    const ctrl = new AbortController();
    setLoad({ status: "loading" });
    void api.get("/v1/progress", { signal: ctrl.signal }).then((r) => {
      if (ctrl.signal.aborted) return;
      setLoad(
        r.ok
          ? { status: "ready", dto: r.value }
          : { status: "failed", message: generalMessage(r.error) },
      );
    });
    return () => ctrl.abort();
  }, [attempt]);

  const handleRedeem = async (itemId: string) => {
    setBusyRewardId(itemId);
    setRewardFeedback(null);
    const r = await api.post("/v1/rewards/redeem", { itemId });
    setBusyRewardId(null);
    if (!r.ok) {
      setRewardFeedback({ kind: "err", text: generalMessage(r.error) });
      return;
    }
    setLoad((prev) =>
      prev.status === "ready"
        ? { status: "ready", dto: applyRewardsState(prev.dto, r.value) }
        : prev,
    );
    setRewardFeedback({
      kind: "ok",
      text:
        itemId === "shield"
          ? "Perisai runtunan bertambah! Runtunanmu makin aman."
          : "Hadiah terbuka dan langsung dipakai maskotmu!",
    });
    void refreshHome();
  };

  const handleEquip = async (accessory: string) => {
    setBusyRewardId(accessory);
    setRewardFeedback(null);
    const r = await api.patch("/v1/rewards/equip", { accessory });
    setBusyRewardId(null);
    if (!r.ok) {
      setRewardFeedback({ kind: "err", text: generalMessage(r.error) });
      return;
    }
    setLoad((prev) =>
      prev.status === "ready"
        ? { status: "ready", dto: applyRewardsState(prev.dto, r.value) }
        : prev,
    );
    setRewardFeedback({ kind: "ok", text: "Gaya maskot berhasil diganti!" });
    void refreshHome();
  };

  if (load.status === "loading") return <LoadingState text="Sebentar, aku hitung progresmu…" />;
  if (load.status === "failed")
    return <ErrorState message={load.message} onRetry={() => setAttempt((n) => n + 1)} />;

  const missions = home === null ? undefined : missionsFromDto(home);
  return (
    <ProgresScreen
      view={progresView(
        load.dto,
        (subjectId, chapterId) => chapters[subjectId]?.find((c) => c.id === chapterId)?.title,
      )}
      {...(missions === undefined ? {} : { missions })}
      {...(home === null ? {} : { dailySweepCompleted: home.dailySweepCompleted })}
      busyRewardId={busyRewardId}
      rewardFeedback={rewardFeedback}
      onRedeem={(id) => void handleRedeem(id)}
      onEquip={(acc) => void handleEquip(acc)}
    />
  );
}
