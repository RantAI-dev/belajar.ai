import { beforeAll, describe, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { loadMath } from "../../ui";
import { AnswerBubble } from "./AnswerBubble";
import type { TanyaMessage } from "./types";

type Answer = Extract<TanyaMessage, { kind: "answer" }>;

const answer = (text: string, status: Answer["status"] = "done"): Answer => ({
  id: "m1",
  kind: "answer",
  status,
  parts: [{ text }],
  sources: [
    {
      id: "m1-1",
      number: 1,
      page: 40,
      label: "[1] Matematika VII · hal. 40",
      title: "Matematika VII",
      book: "Matematika VII",
    },
  ],
});

const html = (a: Answer) => renderToStaticMarkup(<AnswerBubble answer={a} />);

beforeAll(async () => {
  expect(await loadMath()).toBe(true);
});

describe("Tanya answer with maths", () => {
  test("a fraction answer is drawn, and its citation pill and source chip stay", () => {
    const out = html(answer("Jadi $ \\frac{1}{4} + \\frac{3}{4} = 1 $ [1]."));
    expect(out).toContain('data-math="inline"');
    expect(out).toContain('aria-label="Sumber: Matematika VII, halaman 40"');
    expect(out).not.toContain("[1].");
    expect(out).toContain("Matematika VII · hal. 40");
  });

  test("a pill after a spaced formula keeps the whole formula on its line", () => {
    const out = html(answer("Jadi $ x + 1 = 2 $[1]."));
    // The nowrap run holds the whole formula, then the pill, then the period.
    expect(out).toMatch(
      /<span class="whitespace-nowrap"><span[^>]*><span data-math="inline"><\/span><\/span><button[^>]*aria-label="Sumber: Matematika VII, halaman 40"/,
    );
    expect(out).not.toContain("<span>$</span>");
  });

  test("a half-streamed formula is plain text, not broken maths", () => {
    const out = html(answer("Jadi $ \\frac{1}{4} + ", "streaming"));
    expect(out).not.toContain("data-math");
    expect(out).toContain("Jadi $ \\frac{1}{4} + ");
  });

  test("an answer with no words yet shows the typing dots", () => {
    const out = html(answer("", "streaming"));
    expect(out).toContain("typing-dot");
    expect(out).toContain("Sebentar, aku cari di bukumu");
  });

  test("money in an answer is not maths", () => {
    expect(html(answer("Harganya Rp5.000 dan $3 [1]."))).not.toContain("data-math");
  });

  test("inline book figures deduplicate by URL and cap at two per answer", () => {
    const withFigures: Answer = {
      id: "m-fig",
      kind: "answer",
      status: "done",
      parts: [{ text: "Lihat diagram [1], [2], [3], [4]." }],
      sources: [
        {
          id: "f1",
          number: 1,
          page: 32,
          label: "[1] IPA VII · hal. 32",
          title: "IPA VII",
          book: "IPA VII",
          figure: { url: "/v1/messages/m-fig/sources/1/figure", caption: "Sel tumbuhan" },
        },
        {
          id: "f2",
          number: 2,
          page: 32,
          label: "[2] IPA VII · hal. 32",
          title: "IPA VII",
          book: "IPA VII",
          figure: { url: "/v1/messages/m-fig/sources/1/figure", caption: "Duplikat URL" },
        },
        {
          id: "f3",
          number: 3,
          page: 33,
          label: "[3] IPA VII · hal. 33",
          title: "IPA VII",
          book: "IPA VII",
          figure: { url: "/v1/messages/m-fig/sources/3/figure", caption: "Sel hewan" },
        },
        {
          id: "f4",
          number: 4,
          page: 34,
          label: "[4] IPA VII · hal. 34",
          title: "IPA VII",
          book: "IPA VII",
          figure: { url: "/v1/messages/m-fig/sources/4/figure", caption: "Ketiga tidak tampil" },
        },
      ],
    };
    const out = html(withFigures);
    expect(out).toContain("Sel tumbuhan");
    expect(out).not.toContain("Duplikat URL");
    expect(out).toContain("Sel hewan");
    expect(out).not.toContain("Ketiga tidak tampil");
  });
});
