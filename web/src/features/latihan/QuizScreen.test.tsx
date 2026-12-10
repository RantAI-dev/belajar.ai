import { beforeAll, describe, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { loadMath } from "../../ui";
import { LatihanSetupScreen } from "./LatihanSetupScreen";
import { QuizScreen } from "./QuizScreen";
import { filterReviewItems, ResultScreen } from "./ResultScreen";
import type { QuizQuestion, ReviewItem } from "./types";

const question: QuizQuestion = {
  id: "q1",
  kind: "single",
  story: "Ibu membeli kue seharga Rp5.000 dan $3 permen.",
  prompt: "Berapakah $\\frac{1}{4} + \\frac{2}{4}$?",
  options: [
    { id: "A", text: "$\\frac{3}{4}$" },
    { id: "B", text: "$\\frac{3}{8}$" },
  ],
};

const noop = () => {};

beforeAll(async () => {
  expect(await loadMath()).toBe(true);
});

describe("Latihan with maths", () => {
  test("the question and its options draw maths; money in the story stays text", () => {
    const out = renderToStaticMarkup(
      <QuizScreen
        topic="Pecahan"
        subjectId="mtk"
        question={question}
        index={0}
        total={5}
        chosen={[]}
        onChoose={noop}
        onPrev={noop}
        onNext={noop}
        onFinish={noop}
        canFinish={false}
        submitting={false}
        submitError={null}
      />,
    );
    expect(out.match(/data-math="inline"/g)?.length).toBe(3);
    expect(out).toContain("Rp5.000 dan $3 permen.");
  });

  test("the explanation in the review draws maths and keeps its [n] marker", () => {
    const out = renderToStaticMarkup(
      <ResultScreen
        result={{
          correct: 0,
          total: 1,
          starsEarned: 0,
          items: [
            {
              question,
              isCorrect: false,
              chosen: ["B"],
              correct: ["A"],
              explanation: "Penyebutnya sama, jadi $\\frac{1+2}{4} = \\frac{3}{4}$ [1].",
              source: null,
            },
          ],
        }}
        againHref="/latihan"
        studyHref="/belajar"
      />,
    );
    expect(out).not.toContain("$\\frac");
    // Latihan shows its source as a link under the explanation; the marker stays as text.
    expect(out).toContain(" [1].");
    expect(out).toContain('data-math="inline"');
  });
});

describe("Latihan redesigned screens", () => {
  test("setup renders visual subject chips, chapter cards with mastery, and count choices without time estimates", () => {
    const out = renderToStaticMarkup(
      <LatihanSetupScreen
        view={{
          subjects: [
            { id: "ipa", label: "IPA" },
            { id: "mtk", label: "Matematika" },
          ],
          chapters: [{ id: "bab-3", label: "Bab 3: Suhu, Kalor, dan Pemuaian" }],
          chapterItems: [
            {
              id: "bab-3",
              number: 3,
              title: "Suhu, Kalor, dan Pemuaian",
              mastery: { topic: "Suhu, Kalor, dan Pemuaian", percent: 60, level: "almost" },
            },
          ],
          subjectId: "ipa",
          chapterId: "bab-3",
          topic: "Suhu, Kalor, dan Pemuaian",
          kind: "normal",
          count: 5,
          counts: [5, 10, 15],
          generation: null,
          error: null,
          funFact: { text: "Kabel listrik dipasang kendor." },
          funFacts: ["Kabel listrik dipasang kendor.", "Es mengapung di air."],
          mastery: [{ topic: "Suhu, Kalor, dan Pemuaian", percent: 60, level: "almost" }],
        }}
        onSubjectChange={noop}
        onChapterChange={noop}
        onKindChange={noop}
        onTopicChange={noop}
        onCountChange={noop}
        onGenerate={noop}
      />,
    );
    expect(out).toContain("1 · Pilih Mapel");
    expect(out).toContain("2 · Pilih Bab");
    expect(out).toContain("Suhu, Kalor, dan Pemuaian");
    expect(out).toContain("Hampir");
    expect(out).toContain("4 · Berapa Soal?");
    expect(out).toContain("Pilihan Ganda");
    expect(out).toContain("Soal Cerita");
    expect(out).toContain("Campuran");
    expect(out).not.toContain("Rekomendasi");
    expect(out).not.toContain("menit");
  });

  test("quiz renders story + multiple-choice (`cerita_multi`) with both scenario card and multi hint", () => {
    const out = renderToStaticMarkup(
      <QuizScreen
        topic="Pemuaian"
        subjectId="fisika"
        question={{
          ...question,
          kind: "multiple",
          story: "Dua kejadian pemuaian diamati di laboratorium.",
        }}
        index={0}
        total={2}
        chosen={["A"]}
        onChoose={noop}
        onPrev={noop}
        onNext={noop}
        onFinish={noop}
        canFinish={false}
        submitting={false}
        submitError={null}
      />,
    );
    expect(out).toContain("Cerita singkat");
    expect(out).toContain("Dua kejadian pemuaian diamati di laboratorium.");
    expect(out).toContain("Soal cerita · Benar lebih dari satu");
    expect(out).toContain("Fisika");
  });

  test("setup switches into the focused generating stage while questions are built", () => {
    const out = renderToStaticMarkup(
      <LatihanSetupScreen
        view={{
          subjects: [{ id: "ipa", label: "IPA" }],
          chapters: [],
          subjectId: "ipa",
          chapterId: "",
          topic: "Suhu, Kalor, dan Pemuaian",
          kind: "normal",
          count: 5,
          counts: [5, 10, 15],
          generation: { stage: "generating", ready: 3, total: 5 },
          error: null,
          funFact: { text: "Kabel listrik dipasang kendor." },
          funFacts: ["Kabel listrik dipasang kendor.", "Es mengapung di air."],
          mastery: [],
        }}
        onSubjectChange={noop}
        onChapterChange={noop}
        onKindChange={noop}
        onTopicChange={noop}
        onCountChange={noop}
        onGenerate={noop}
        onCancelGenerate={noop}
      />,
    );
    expect(out).toContain("Buat soal (3/5)");
    expect(out).toContain("Fakta lain");
    expect(out).toContain("Ubah pengaturan");
  });

  test("quiz renders clickable question navigator pills when onJump is passed", () => {
    const out = renderToStaticMarkup(
      <QuizScreen
        topic="Pecahan"
        subjectId="mtk"
        question={question}
        index={1}
        total={3}
        chosen={[]}
        answeredIndices={[true, false, false]}
        onChoose={noop}
        onPrev={noop}
        onNext={noop}
        onJump={noop}
        onFinish={noop}
        canFinish={false}
        submitting={false}
        submitError={null}
      />,
    );
    expect(out).toContain('aria-label="Navigasi nomor soal"');
    expect(out).toContain("Soal 1, sudah dijawab");
    expect(out).toContain('aria-current="step"');
  });

  test("result hero adapts tone and filterReviewItems preserves original question numbers", () => {
    const items: readonly ReviewItem[] = [
      {
        question: { ...question, id: "q1" },
        isCorrect: true,
        chosen: ["A"],
        correct: ["A"],
        explanation: "Benar.",
        source: null,
      },
      {
        question: { ...question, id: "q2" },
        isCorrect: false,
        chosen: ["B"],
        correct: ["A"],
        explanation: "Perlu dicek.",
        source: null,
      },
    ];
    expect(filterReviewItems(items, "wrong").map((x) => x.no)).toEqual([2]);
    expect(filterReviewItems(items, "right").map((x) => x.no)).toEqual([1]);

    const low = renderToStaticMarkup(
      <ResultScreen
        result={{ correct: 1, total: 5, starsEarned: 0, items }}
        againHref="/latihan"
        studyHref="/belajar"
      />,
    );
    expect(low).toContain("bg-hero");
    expect(low).toContain("Belum tepat (1)");
    expect(low).toContain("Benar (1)");

    const high = renderToStaticMarkup(
      <ResultScreen
        result={{ correct: 4, total: 5, starsEarned: 3, items }}
        againHref="/latihan"
        studyHref="/belajar"
      />,
    );
    expect(high).toContain("bg-celebrate");
  });
});
