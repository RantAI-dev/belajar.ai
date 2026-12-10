# belajar.ai AI Eval & Golden Set (v1)

Evaluasi terukur untuk 3 kapabilitas inti AI `belajar.ai`:

- **Ask (`Tanya`, 22 kasus):** faktual lintas mapel, rumus LaTeX, gambar eksplisit, gambar proaktif di tengah obrolan, follow-up multi-turn (2–3 giliran), serta guardrail penolakan di luar buku.
- **Learn (`Belajar`, 8 skenario 3–4 turn):** alur `explain -> check -> umpan balik jawaban siswa (benar/salah) -> quiz 3 soal`.
- **Practice (`Latihan`, 12 skenario):** 4 tipe soal (`mcq_normal`, `mcq_multiple_correct`, `mcq_story`, `mcq_mixed`), uji anti-kebocoran _"perhatikan gambar"_, verifikasi `/api/v1/practice/grade`, dan penolakan topik di luar buku.

Total: **42 kasus** berbasis buku siswa kelas 7–12 (kelas 1–6 akan ditambahkan di v2 setelah ingest SD selesai).

## Cara menjalankan

Runner berjalan **serial (`concurrency = 1`)** supaya aman terhadap KB dan LLM lokal. Tidak ada URL atau key yang di-hardcode di repo — arahkan lewat env atau `--env-file`:

```bash
# Jalankan seluruh golden set (42 kasus)
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env

# Filter per kapabilitas atau prefix ID untuk iterasi cepat
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env --only ask --limit 5
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env --only learn --id learn-ipa7
bun eval/run.ts --env-file ~/.config/belajar-pilot/pilot-upstream.env --only practice --limit 3
```

Hasil scorecard tersimpan di `/tmp/belajar-eval-<timestamp>/` (`report.md` dan `report.json`), atau arahkan dengan `--out <dir>`.
