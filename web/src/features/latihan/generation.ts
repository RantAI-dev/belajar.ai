import type { Generation } from "./types";

/** What the progress card says at each stage of generation. */
export const generationText = (
  g: Generation | null,
): { readonly headline: string; readonly detail: string } => {
  if (g === null)
    return {
      headline: "Aku siap membuatkan soal!",
      detail: "Pilih mapel, bab dan jenis soal, lalu tekan Buatkan soal.",
    };
  switch (g.stage) {
    case "retrieval":
      return { headline: "Aku cari bahannya di bukumu…", detail: "Sebentar, ya." };
    case "generating":
      return {
        headline: "Sebentar ya, soalmu sedang dibuat…",
        detail: `${g.ready} dari ${g.total} soal sudah jadi.`,
      };
    case "checking":
      return {
        headline: "Aku cek dulu setiap soal…",
        detail: "Supaya kunci jawabannya pasti benar.",
      };
    case "labelling":
      return { headline: "Hampir selesai!", detail: "Aku rapikan soal-soalnya." };
    case "ready":
      return { headline: "Soalmu sudah siap!", detail: "Ayo mulai kerjakan." };
  }
};

/** The numbered slots under the bar: done up to `ready`. Shown only for short sets. */
export const slotsOf = (
  g: Generation,
): readonly { readonly n: number; readonly done: boolean }[] =>
  g.total > 5 ? [] : Array.from({ length: g.total }, (_, i) => ({ n: i + 1, done: i < g.ready }));

export type GenerationStepState = "done" | "active" | "pending";

export type GenerationStep = {
  readonly id: "retrieval" | "generating" | "checking" | "ready";
  readonly label: string;
  readonly state: GenerationStepState;
};

const STAGE_RANK: Readonly<Record<Generation["stage"], number>> = {
  retrieval: 0,
  generating: 1,
  checking: 2,
  labelling: 2,
  ready: 3,
};

/** Four visible pipeline milestones for the focused generation screen. */
export const generationSteps = (g: Generation): readonly GenerationStep[] => {
  const rank = STAGE_RANK[g.stage];
  const defs: readonly { readonly id: GenerationStep["id"]; readonly label: string }[] = [
    { id: "retrieval", label: "Cari di buku" },
    {
      id: "generating",
      label: g.stage === "generating" ? `Buat soal (${g.ready}/${g.total})` : "Buat soal",
    },
    { id: "checking", label: "Cek jawaban" },
    { id: "ready", label: "Siap" },
  ];
  return defs.map((step, i) => ({
    ...step,
    state: g.stage === "ready" || i < rank ? "done" : i === rank ? "active" : "pending",
  }));
};
