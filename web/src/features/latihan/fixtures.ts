// Demo content the API does not provide.
import { SUBJECTS } from "../../ui";
import type { Choice } from "./types";

export const LATIHAN_SUBJECTS: readonly Choice[] = SUBJECTS.map((s) => ({
  id: s.id,
  label: s.name,
}));

/** The set sizes the server makes. */
export const PRACTICE_COUNTS: readonly number[] = [5, 10, 15];

/** "Tahukah kamu?" while a set is being made, one primary fact per subject. */
export const FUN_FACTS: Readonly<Record<string, string>> = {
  ipa: "Kabel listrik dipasang agak kendor di siang hari, karena di malam hari kabel menyusut saat suhunya turun.",
  mtk: "Angka nol baru dipakai sebagai bilangan sekitar 1.500 tahun lalu. Tanpa nol, menulis angka 2026 jauh lebih repot!",
  bing: "Kata bahasa Inggris yang paling sering dipakai adalah “the”.",
  bind: "Bahasa Indonesia diikrarkan sebagai bahasa persatuan pada Sumpah Pemuda, 28 Oktober 1928.",
  ips: "Indonesia punya lebih dari 17.000 pulau, jadi negara kepulauan terbesar di dunia.",
  inf: "Komputer hanya mengenal dua angka, 0 dan 1. Semua gambar dan lagu di HP-mu tersimpan sebagai deretan 0 dan 1.",
  pp: "Lambang Garuda Pancasila punya 17 helai bulu di sayapnya, sesuai tanggal kemerdekaan Indonesia.",
  pai: "Kata “salat” berasal dari bahasa Arab yang berarti doa.",
};

const EXTRA_FUN_FACTS: Readonly<Record<string, readonly string[]>> = {
  ipa: [
    "Air justru mengembang ketika membeku jadi es — itu sebabnya es batu selalu mengapung di gelasmu!",
    "Panas matahari sampai ke bumi melewati ruang hampa tanpa zat perantara lewat perpindahan kalor secara radiasi.",
  ],
  mtk: [
    "Jumlah semua sudut dalam segitiga selalu tepat 180°, sebesar atau sekecil apa pun segitiganya.",
    "Bilangan prima adalah bilangan lebih dari 1 yang hanya bisa dibagi 1 dan dirinya sendiri; satu-satunya bilangan prima genap adalah 2.",
  ],
  bing: [
    "Huruf yang paling sering muncul di teks bahasa Inggris adalah huruf “E”.",
    "Kata “alphabet” berasal dari dua huruf pertama abjad Yunani: alpha dan beta.",
  ],
  bind: [
    "Kata baku bahasa Indonesia dicatat dalam KBBI (Kamus Besar Bahasa Indonesia) yang terus diperbarui mengikuti zaman.",
  ],
  ips: [
    "Garis khatulistiwa melintasi Indonesia, salah satunya tepat di Kota Pontianak, Kalimantan Barat.",
  ],
  inf: [
    "Istilah “bug” untuk kesalahan program populer sejak seekor ngengat sungguhan tersangkut di komputer relay tahun 1947.",
  ],
  pp: [
    "Bhinneka Tunggal Ika diambil dari Kitab Sutasoma karya Mpu Tantular pada masa Kerajaan Majapahit.",
  ],
  pai: ["Al-Qur'an terdiri dari 114 surah dan 30 juz yang diturunkan secara berangsur-angsur."],
};

export const funFactFor = (subjectId: string): string =>
  FUN_FACTS[subjectId] ?? FUN_FACTS.ipa ?? "";

/** All fun facts for a subject so students can cycle through them while waiting. */
export const funFactsFor = (subjectId: string): readonly string[] => {
  const first = funFactFor(subjectId);
  const rest = EXTRA_FUN_FACTS[subjectId] ?? [];
  return first === "" ? rest : [first, ...rest];
};
