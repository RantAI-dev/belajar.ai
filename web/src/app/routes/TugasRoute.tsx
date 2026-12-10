import { useEffect, useRef, useState } from "react";
import { useNavigate, useParams } from "react-router";
import { api } from "../../contracts/client";
import { generalMessage } from "../../contracts/messages";
import { postStream } from "../../contracts/sse";
import {
  funFactsFor,
  GeneratingStage,
  type Generation,
  type PracticeSetDto,
  parseProgress,
  parseReady,
} from "../../features/latihan";
import { ButtonLink, Card, ErrorState, LoadingState } from "../../ui";
import { useAbortOnLeave } from "../leave";
import { rememberSet } from "../practiceCache";

const NO_SET = "Soalnya belum jadi. Coba lagi, ya.";

type Stage =
  | { readonly kind: "looking" }
  | { readonly kind: "missing" }
  | {
      readonly kind: "making";
      readonly subjectId: string;
      readonly topic: string;
      readonly generation: Generation;
    }
  | {
      readonly kind: "failed";
      readonly message: string;
      readonly subjectId: string;
      readonly topic: string;
    };

/**
 * `/latihan/tugas/:assignmentId`: a teacher's assignment. A set already made for it opens (or its
 * result, once submitted); otherwise the server makes one with the assignment's own settings.
 */
export function TugasRoute() {
  const { assignmentId = "" } = useParams();
  const navigate = useNavigate();
  const controller = useAbortOnLeave();
  const [stage, setStage] = useState<Stage>({ kind: "looking" });
  const [attempt, setAttempt] = useState(0);
  // StrictMode runs effects twice in development; one assignment makes one set.
  const started = useRef<number | null>(null);

  useEffect(() => {
    if (started.current === attempt) return;
    started.current = attempt;
    const ctrl = controller();
    void (async () => {
      const list = await api.get("/v1/me/assignments", { signal: ctrl.signal });
      if (ctrl.signal.aborted) return;
      if (!list.ok) {
        setStage({ kind: "failed", message: generalMessage(list.error), subjectId: "", topic: "" });
        return;
      }
      const row = list.value.data.find((r) => r.assignment.id === assignmentId);
      if (row === undefined) return setStage({ kind: "missing" });
      const { assignment: a, progress } = row;
      if (progress.practiceSetId) {
        const setId = progress.practiceSetId;
        navigate(progress.state === "done" ? `/latihan/${setId}/hasil` : `/latihan/${setId}`, {
          replace: true,
        });
        return;
      }
      setStage({
        kind: "making",
        subjectId: a.subjectId,
        topic: a.topic,
        generation: { stage: "retrieval", ready: 0, total: a.totalQuestions },
      });
      const got: { set: PracticeSetDto | null } = { set: null };
      const r = await postStream(
        "/v1/practice-sets",
        {
          assignmentId: a.id,
          subjectId: a.subjectId,
          topic: a.topic,
          ...(a.chapterId ? { chapterId: a.chapterId } : {}),
          practiceType: a.practiceType,
          totalQuestions: a.totalQuestions,
        },
        {
          signal: ctrl.signal,
          onEvent: (e) => {
            if (e.event === "progress") {
              const g = parseProgress(e.data);
              if (g !== null) setStage((s) => (s.kind === "making" ? { ...s, generation: g } : s));
            } else if (e.event === "ready") {
              got.set = parseReady(e.data);
            }
          },
        },
      );
      if (r.ok && r.value === "aborted") return;
      const ready = got.set;
      if (!r.ok || ready === null) {
        setStage({
          kind: "failed",
          message: r.ok ? NO_SET : generalMessage(r.error),
          subjectId: a.subjectId,
          topic: a.topic,
        });
        return;
      }
      rememberSet(ready);
      navigate(`/latihan/${ready.id}`, { replace: true });
    })();
  }, [assignmentId, attempt, controller, navigate]);

  if (stage.kind === "looking") return <LoadingState text="Membuka tugasmu…" />;
  if (stage.kind === "missing") {
    return (
      <Card className="mx-auto flex w-full max-w-[560px] flex-col items-start gap-3">
        <h1 className="m-0 font-display text-[24px] font-semibold">Tugas ini tidak ditemukan</h1>
        <p className="m-0 text-[16px] font-semibold text-ink-muted">
          Mungkin gurumu sudah menghapusnya, atau kamu sudah keluar dari kelasnya.
        </p>
        <ButtonLink href="/" variant="secondary">
          Kembali ke Beranda
        </ButtonLink>
      </Card>
    );
  }
  if (stage.kind === "failed") {
    return <ErrorState message={stage.message} onRetry={() => setAttempt((n) => n + 1)} />;
  }
  return (
    <GeneratingStage
      subjectId={stage.subjectId}
      topic={stage.topic}
      generation={stage.generation}
      facts={funFactsFor(stage.subjectId)}
    />
  );
}
