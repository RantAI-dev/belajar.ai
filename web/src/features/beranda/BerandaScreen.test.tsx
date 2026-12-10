import { describe, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { BerandaScreen } from "./BerandaScreen";
import type { BerandaView } from "./types";

const BASE_VIEW: BerandaView = {
  studentName: "Rani",
  level: 3,
  levelTitle: "Penjelajah Bab",
  stars: 65,
  lifetimeStars: 210,
  streakDays: 5,
  streakShields: 1,
  dailySweepCompleted: false,
  equippedAccessory: "glasses",
  mood: { expression: "happy", line: "Semangat terus, Rani!" },
  missions: [
    { id: "ask", text: "Tanya 1 pertanyaan", done: true, stars: 10, href: "/tanya" },
    { id: "lesson", text: "Selesaikan 1 bab", done: false, stars: 10, href: "/belajar/ipa/bab-4" },
    { id: "practice", text: "Selesaikan 1 latihan", done: false, stars: 10, href: "/latihan" },
  ],
  continueLesson: {
    subjectId: "ipa",
    chapterTitle: "Suhu, Kalor, dan Pemuaian",
    step: 1,
    totalSteps: 3,
    href: "/belajar/ipa/bab-4",
  },
  subjects: [
    { subjectId: "ipa", progressLabel: "1 dari 6 bab", progress: 17, href: "/belajar/ipa" },
  ],
};

describe("BerandaScreen", () => {
  test("renders blue hero with 3D mascot, level, shield, quick prompts, sweep bonus, continue card, and progres strip", () => {
    const html = renderToStaticMarkup(<BerandaScreen view={BASE_VIEW} onAsk={() => {}} />);
    expect(html).toContain("Halo, Rani!");
    expect(html).toContain("Lv. 3 · Penjelajah Bab");
    expect(html).toContain("1 Perisai Runtunan");
    expect(html).toContain("Coba tanya:");
    expect(html).toContain("Kenapa rel kereta diberi celah?");
    expect(html).not.toContain("Jawabanku selalu dari buku pelajaranmu");
    expect(html).toContain("Sapu bersih semua misi hari ini untuk bonus ekstra");
    expect(html).toContain("+15");
    expect(html).toContain("Lanjutkan petualangan: Suhu, Kalor, dan Pemuaian");
    expect(html).toContain("Langkah 2 dari 3");
    expect(html).toContain("Progres &amp; Lemari Maskot");
    expect(html).toContain("65 bintang siap ditukar");
    expect(html).toContain("Runtunan 5 hari · 1 perisai");
  });

  test("shows completed sweep state and balanced quick-start card when no continueLesson exists", () => {
    const html = renderToStaticMarkup(
      <BerandaScreen
        view={{
          ...BASE_VIEW,
          dailySweepCompleted: true,
          streakShields: 0,
          continueLesson: null,
        }}
        onAsk={() => {}}
      />,
    );
    expect(html).toContain("Sapu bersih selesai! Bonus harian sudah masuk.");
    expect(html).toContain("Mau belajar apa sekarang?");
    expect(html).toContain("Belajar bab dari buku");
    expect(html).toContain("Latihan soal cepat");
    expect(html).not.toContain("Perisai Runtunan");
  });
});
