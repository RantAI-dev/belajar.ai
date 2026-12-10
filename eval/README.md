# belajar.ai AI Eval & Golden Set (v1)

Evaluasi terukur untuk 3 kapabilitas inti AI `belajar.ai`:

- **Ask (`Tanya`, 22 kasus):** faktual lintas mapel, rumus LaTeX, gambar eksplisit, gambar proaktif di tengah obrolan, follow-up multi-turn (2–3 giliran), serta guardrail penolakan di luar buku.
- **Learn (`Belajar`, 8 skenario 3–4 turn):** alur `explain -> check -> umpan balik jawaban siswa (benar/salah) -> quiz 3 soal`.
- **Practice (`Latihan`, 12 skenario):** 4 tipe soal (`mcq_normal`, `mcq_multiple_correct`, `mcq_story`, `mcq_mixed`), uji anti-kebocoran _"perhatikan gambar"_, verifikasi `/api/v1/practice/grade`, dan penolakan topik di luar buku.
- **Multimodal (`eval/run-multimodal.ts`, 64 kasus):** pengambilan gambar dari buku, termasuk kasus negatif yang tidak boleh menampilkan gambar.

Total: **42 kasus inti** berbasis buku siswa kelas 7–12 (kelas 1–6 akan ditambahkan di v2 setelah ingest SD selesai).

## Cara menjalankan

Runner berjalan **serial (`concurrency = 1`)** supaya aman terhadap KB dan LLM lokal. Tidak ada URL atau key yang di-hardcode di repo — arahkan lewat env atau `--env-file`:

```bash
# Jalankan seluruh golden set (42 kasus)
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env

# Filter per kapabilitas atau prefix ID untuk iterasi cepat
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env --only ask --limit 5
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env --only learn --id learn-ipa7
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env --only practice --limit 3

# Multimodal (bucket dan limit opsional)
bun eval/run-multimodal.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env --bucket explicit_visual
```

Env yang dibaca: `EVAL_UPSTREAM_URL` (atau `PILOT_PUBLIC_URL`) dan `EVAL_CLIENT_KEYS` (atau `PILOT_CLIENT_KEYS`, format `7.ask=...,8.learn=...`). `--env-file` hanya menambah nilai yang belum ada di environment.

## Kode keluar

| Kode | Arti |
|---:|---|
| `0` | Semua kasus lulus. |
| `1` | Ada kasus gagal, error, atau gangguan infra (termasuk smoke melewati batas waktu). |
| `2` | Argumen atau konfigurasi salah: flag tidak dikenal, filter tidak menemukan kasus, env file tidak terbaca, URL tidak valid, atau key upstream tidak lengkap. |

Runner tidak pernah menganggap "selesai" sebagai lulus: kode `0` hanya keluar kalau setiap kasus berstatus `pass`.

## Penolakan vs gangguan (infra)

Penolakan hanya lulus kalau engine benar-benar menolak:

- **Practice:** `event: error` dengan `code: pipeline_failed` dan pesan persis `the books have nothing on this topic`.
- **Ask:** chunk final dengan `grounded: false`. Stream yang terpotong sebelum chunk final tidak dihitung sebagai penolakan.

Semua yang lain adalah **infra**, bukan penolakan: `status: 503` / `code: retrieval_degraded`, `5xx` lain, error jaringan, dan timeout. Kasus seperti itu dicatat berstatus `infra`, laporannya menampilkan `INFRA`, dan runner keluar `1`.

## Hasil run

Setiap run ditulis ke `eval/runs/<UTC timestamp>-<runner>/` (runner: `golden`, `multimodal`, atau `smoke`). Gunakan `--out <dir>` untuk menimpa lokasi. Isinya:

| File | Isi |
|---|---|
| `manifest.json` | Nama runner, git commit (`git rev-parse HEAD`), waktu mulai/selesai, argumen CLI, **host** engine saja (tanpa key atau env), jumlah kasus, dan hitungan `pass`/`fail`/`infra`. |
| `events.jsonl` | Satu baris JSON per kasus, ditulis begitu kasus selesai. Run yang crash tetap meninggalkan data kasus yang sudah jalan. |
| `report.md` | Scorecard yang sama dengan yang dicetak ke terminal. |
| `report.json` | Hasil lengkap per kasus (check, durasi, preview). |

`eval/runs/` diabaikan git; jangan commit hasil run.

## Membandingkan dua run

```bash
bun eval/compare.ts eval/runs/<runLama> eval/runs/<runBaru>
```

Mencocokkan kasus berdasarkan `id` dari `events.jsonl` kedua run, lalu mencetak tabel flip (`pass→fail`, `fail→pass`, `pass→infra`, dst.) beserta hitungan pass/fail/infra dan kasus yang hanya ada di salah satu run. Keluar `1` kalau ada `pass→fail` atau `pass→infra`; `0` kalau tidak ada regresi; `2` kalau direktori/`events.jsonl` tidak terbaca.

## Smoke (L1)

```bash
bun eval/run.ts --smoke --env-file ~/.config/belajar-pilot/pilot-upstream.env
```

Menjalankan daftar tetap `SMOKE_IDS` dari `eval/smoke.ts` (8 kasus: ask faktual, LaTeX, gambar, multi-turn, penolakan, satu pelajaran `learn`, satu latihan yang sekaligus menguji grading, dan satu penolakan latihan) dengan batas **120 detik** untuk seluruh run (pembuatan latihan saja butuh 20–30 detik di pilot). Melewati batas itu adalah kegagalan infra: sisa kasus dicatat `infra`, `manifest.json` menandai `timedOut: true`, dan runner keluar `1`.

## Catatan grading

`/api/v1/practice/grade` dibaca dari `questions[].correct` dan `score` (0–100). `results` hanya fallback kalau `questions` tidak ada. Selain semua benar (`100`) dan semua salah (`0`), runner mengecek kasus hanya satu dari N jawaban benar: skornya harus `round(100/N)` — ini menangkap bug denominator lama.
