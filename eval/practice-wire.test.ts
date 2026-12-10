import { describe, expect, test } from "bun:test";
import {
  evaluateGrading,
  gradeCorrectness,
  normalizePracticeQuestions,
  parseGradeResponse,
} from "./practice-wire";

const engineQuestion = {
  question_id: "q1",
  type: "mcq_single",
  scenario: null,
  question: "Alat pengukur suhu adalah ...",
  options: { A: "Termometer", B: "Barometer", C: "Higrometer", D: "Anemometer" },
  answer_key: "a",
  pembahasan: "Termometer mengukur suhu.",
  source: { title: "IPA VII", number: 1, cited: true },
};

describe("practice generate wire", () => {
  test("reads the engine's question_id, options map, answer_key, scenario and pembahasan", () => {
    const questions = normalizePracticeQuestions([engineQuestion]);
    expect(questions).toHaveLength(1);
    const question = questions[0];
    expect(question?.id).toBe("q1");
    expect(question?.type).toBe("mcq_normal");
    expect(question?.options.map((o) => o.text)).toEqual([
      "Termometer",
      "Barometer",
      "Higrometer",
      "Anemometer",
    ]);
    expect(question?.options.map((o) => o.label)).toEqual(["A", "B", "C", "D"]);
    expect(question?.answer).toEqual(["A"]);
    expect(question?.explanation).toBe("Termometer mengukur suhu.");
    expect(question?.source?.title).toBe("IPA VII");
  });

  test("maps mcq_multi and story questions to the semantic names the checks use", () => {
    const [multi, story, storyMulti] = normalizePracticeQuestions([
      { ...engineQuestion, type: "mcq_multi", answer_key: ["A", "B"] },
      { ...engineQuestion, type: "mcq_single", scenario: "Ayu mengukur suhu tubuh." },
      { ...engineQuestion, type: "mcq_multi", scenario: "Ayu mengukur suhu tubuh.", answer_key: ["A", "B"] },
    ]);
    expect(multi?.type).toBe("mcq_multiple_correct");
    expect(story?.type).toBe("mcq_story");
    expect(story?.story).toBe("Ayu mengukur suhu tubuh.");
    expect(storyMulti?.type).toBe("mcq_story_multi");
  });

  test("still reads the old Elise options array and answer field", () => {
    const [old] = normalizePracticeQuestions([
      {
        id: "old-1",
        type: "mcq_story",
        story: "Cerita panjang yang cukup untuk aturan empat puluh karakter.",
        question: "Apa jawabannya?",
        options: [
          { label: "A", text: "Satu" },
          { label: "B", text: "Dua" },
          { label: "C", text: "Tiga" },
          { label: "D", text: "Empat" },
        ],
        answer: ["B"],
        explanation: "Dua adalah jawabannya.",
      },
    ]);
    expect(old?.id).toBe("old-1");
    expect(old?.answer).toEqual(["B"]);
    expect(old?.options).toHaveLength(4);
  });
});

describe("grading parser", () => {
  const total = 5;
  const right = {
    questions: Array.from({ length: total }, (_, i) => ({
      question_id: `q${i + 1}`,
      correct: true,
    })),
    score: 100,
  };
  const wrong = {
    questions: Array.from({ length: total }, (_, i) => ({
      question_id: `q${i + 1}`,
      correct: false,
    })),
    score: 0,
  };
  const oneOfFive = {
    questions: Array.from({ length: total }, (_, i) => ({
      question_id: `q${i + 1}`,
      correct: i === 0,
    })),
    score: 20,
  };

  test("reads questions[].correct and the 0-100 score", () => {
    expect(gradeCorrectness({ questions: right.questions })).toEqual([
      true,
      true,
      true,
      true,
      true,
    ]);
    expect(evaluateGrading({ total, allRight: right, allWrong: wrong, partial: oneOfFive }))
      .toMatchObject({ passed: true });
  });

  test("one of N right must score round(100/N), catching the old denominator bug", () => {
    const checks = evaluateGrading({
      total,
      allRight: right,
      allWrong: wrong,
      partial: { ...oneOfFive, score: 1 },
    });
    expect(checks.passed).toBe(false);
    expect(checks.detail).toContain("oneOf5=1/20");
  });

  test("falls back to the old results array when questions is absent", () => {
    const response = parseGradeResponse({
      results: [{ correct: true }, { correct: false }],
      score: 50,
    });
    expect(gradeCorrectness(response ?? {})).toEqual([true, false]);
  });

  test("one of six right rounds to 17", () => {
    const six = Array.from({ length: 6 }, (_, i) => ({ correct: i === 0 }));
    const checks = evaluateGrading({
      total: 6,
      allRight: { questions: Array.from({ length: 6 }, () => ({ correct: true })), score: 100 },
      allWrong: { questions: Array.from({ length: 6 }, () => ({ correct: false })), score: 0 },
      partial: { questions: six, score: 17 },
    });
    expect(checks.passed).toBe(true);
  });
});
