import { useEffect, useState } from "react";
import type { components } from "../contracts/api.gen";
import { api } from "../contracts/client";
import { generalMessage } from "../contracts/messages";
import { type ChapterDto, type SubjectEntry, subjectEntry } from "../features/belajar";
import { SUBJECTS } from "../ui";

export type SubjectDto = components["schemas"]["SubjectDto"];

export type SubjectGrid =
  | { readonly status: "ready"; readonly entries: readonly SubjectEntry[] }
  | { readonly status: "failed"; readonly message: string };

const DEFAULT_SUBJECTS: readonly SubjectDto[] = SUBJECTS.map((s) => ({
  id: s.id,
  name: s.name,
  mapel: s.name,
  documentCount: 0,
}));

/**
 * The subject cards with the student's progress: GET /v1/subjects, then each subject's chapters.
 * Supports both the curated SMP subjects and dynamic SD/SMA/SMK subjects returned per grade.
 * Cards show "…" until their chapters arrive; a subject whose chapters fail keeps that label.
 */
export function useSubjectGrid(): {
  readonly subjects: readonly SubjectDto[];
  readonly grid: SubjectGrid;
  /** Each subject's chapters, once they arrived. */
  readonly chapters: Readonly<Record<string, readonly ChapterDto[]>>;
  readonly retry: () => void;
} {
  const [subjects, setSubjects] = useState<readonly SubjectDto[]>(DEFAULT_SUBJECTS);
  const [chapters, setChapters] = useState<Readonly<Record<string, readonly ChapterDto[]>>>({});
  const [failed, setFailed] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    void attempt;
    const ctrl = new AbortController();
    setFailed(null);
    void (async () => {
      const r = await api.get("/v1/subjects", { signal: ctrl.signal });
      if (ctrl.signal.aborted) return;
      if (!r.ok) {
        setFailed(generalMessage(r.error));
        return;
      }
      const list = r.value.data;
      setSubjects(list);
      await Promise.all(
        list.map(async (s) => {
          const c = await api.get("/v1/subjects/{subjectId}/chapters", {
            pathParams: { subjectId: s.id },
            signal: ctrl.signal,
          });
          if (c.ok && !ctrl.signal.aborted)
            setChapters((all) => ({ ...all, [s.id]: c.value.data }));
        }),
      );
    })();
    return () => ctrl.abort();
  }, [attempt]);

  const retry = () => setAttempt((n) => n + 1);
  if (failed !== null)
    return { subjects, grid: { status: "failed", message: failed }, chapters, retry };
  return {
    subjects,
    grid: {
      status: "ready",
      entries: subjects.map((s) => subjectEntry(s.id, chapters[s.id] ?? null, s.name)),
    },
    chapters,
    retry,
  };
}
