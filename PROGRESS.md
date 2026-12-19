# SiapKredit — Progress

Target: demo web app "SiapKredit" selesai end-to-end — Agent 1 Pendamping UMKM (chat + foto + kartu kesiapan + kirim ke BPR) dan Agent 2 Analis Kredit BPR (dashboard + detail skor/flags/rekomendasi + memo editable + keputusan manusia + bonus simulasi pemantauan).

Prinsip: **LLM talks, code calculates.** Semua angka berasal dari Rust deterministik; LLM hanya berdialog/menjelaskan/menyusun draft.

---

## Fase 1 — Fondasi & backend inti

- [x] Root monorepo: `backend/`, `frontend/`, `docker-compose.yml` (postgres:16 saja), `.gitignore`, `.env.example`, `backend/Cargo.lock`
- [x] `docker-compose.yml` dengan healthcheck + volume; port dapat dioverride via `POSTGRES_PORT` (lokal: 5433)
- [x] `backend/.env.example` persis sesuai spesifikasi; `backend/.env` (git-ignored) `DEMO_MODE=scripted`
- [x] `config.rs` (env + auto-chdir ke `backend/`), `db.rs` (PgPool + migrasi startup), `error.rs` (error JSON ramah Indonesia)
- [x] Migrasi `0001_init.sql`: `applicants`, `messages`, `transactions`, `documents`, `applications`, `monitoring_snapshots`
- [x] Semua query memakai `sqlx::query_as` runtime + `FromRow` (tanpa makro compile-time)
- [x] Binaries `server` (Axum :8080, serve API + `/uploads` + SPA `frontend/dist`, fallback 404 JSON) dan `seed` (reset + isi 3 nasabah demo)

## Fase 2 — Mesin kredit deterministik & LLM layer

- [x] `finance.rs`: agregasi omzet/biaya/laba, proyeksi 30 hari bila data < 30 hari, musiman per bulan, kemampuan angsuran, angsuran anuitas, rasio, format Rupiah/angka Indonesia
- [x] `scoring.rs`: skor 0–100 dari 6 faktor berbobot (Kemampuan bayar 30, Stabilitas arus kas 20, Lama usaha 15, Kelengkapan dokumen 15, Margin laba 10, Rekam jejak transaksi 10) + alasan per faktor + kategori + rekomendasi plafon/tenor + langkah berikutnya
- [x] `anomalies.rs`: deteksi anomali (lonjakan pendapatan mingguan, setoran bank tanpa keterangan, fluktuasi arus kas, margin laba, dll.) + `severity` HIGH/MEDIUM/LOW + peringatan dini pemantauan
- [x] `fixtures.rs`: fixture deterministik hero (28 hari), Dedi (kuat/bersih), Sari (tidak layak, 2 HIGH flags); anchor tanggal relatif terhadap hari ini
- [x] `llm/`: trait `LlmClient` object-safe (`chat_with_tools` tool loop maks. 6 langkah + `generate_json_raw`), fungsi `generate_json<T>` dengan schema `schemars` + retry sekali, implementasi Anthropic Messages API & OpenAI-compatible, timeout 25 detik, tanpa nama model hardcoded
- [x] `prompts.rs`: system prompt & prompt terstruktur (analisis, memo) yang menegaskan larangan mengarang angka
- [x] `engine.rs`: orkestrasi DB → perhitungan → view API (`ReadinessCard`, `ApplicationDetail`, `FinanceView`, monitoring)
- [x] `scripted.rs`: replay percakapan hero (foto → tanya dokumen → kartu kesiapan → follow-up), canned analysis & memo, merge helpers; fallback otomatis bila live LLM gagal
- [x] `cargo test`: **12 passed, 0 failed** (matematika keuangan, fixture hero/Dedi/Sari, keamanan data kosong)
- [x] `cargo build` tanpa warning

## Fase 3 — API & routes

- [x] `GET /api/health`, `GET /api/applications`, `GET /api/applications/:id`
- [x] `POST /api/chat` (teks + gambar base64 → `uploads/`), `GET /api/applicants/:id/messages` (polling 3 detik)
- [x] `POST /api/applications/:id/submit`, `POST .../analyze`, `POST .../memo` + `PATCH .../memo`
- [x] `POST /api/applications/:id/decision` (validasi alasan wajib, draft → 409, re-decide diizinkan)
- [x] `POST /api/applications/:id/monitor-demo` (idempoten via `monitoring_snapshots`)
- [x] `POST /api/demo/reset`
- [x] Verifikasi curl semua route utama, validasi body JSON rusak → error JSON ramah, 404 API JSON

## Fase 4 — Frontend React/Vite/TS/Tailwind

- [x] Setup Vite + React 18 + TS + Tailwind (token tema hijau finance/healthcare, animasi `fade-up`, `row-flash`, `typing-dot`, `shake`, `scrollbar-slim`, `chat-bg`, font Plus Jakarta Sans bundled)
- [x] Komponen UI bergaya shadcn manual: `button`, `badge`, `card`, `input`, `textarea`, `skeleton`, `table`
- [x] `lib/`: `api.ts` (fetch wrapper + `ApiError` + `errorMessage`), `types.ts`, `format.ts` (Rupiah via `Intl.NumberFormat('id-ID')`, tanggal/waktu Indonesia), `theme.ts`, `storage.ts`, `utils.ts`
- [x] `App.tsx`: React Query v5 (`retry: 1`, `refetchOnWindowFocus: false`), React Router v6, ErrorBoundary, halaman 404 ramah, Toaster (`sonner`, top-center)
- [x] `AppShell`: navigasi Tampilan UMKM / Tampilan BPR, tombol **Reset demo** (API reset → bersihkan `localStorage` & cache → navigate `/umkm` → invalidasi → toast)
- [x] `ChatPage` (`/umkm`): UI ala WhatsApp, bubble user/assistant + timestamp + centang, indikator mengetik, lampiran foto (input file + pratinjau + hapus), tombol **Pakai foto contoh**, kirim via Enter (Shift+Enter baris baru), auto-scroll, error/retry state, empty state dengan **Mulai cerita usahaku**
- [x] `ReadinessCard` inline di chat: gauge skor, kategori, 4 metrik, saran plafon + tenor, catatan pengajuan, checklist dokumen, langkah berikutnya, tombol **Kirim ke BPR** → status terkirim
- [x] `DashboardPage` (`/bpr`): 4 kartu statistik, tabel pengajuan dengan skor/kategori/flag, polling 3 detik, animasi flash baris baru, responsif (scroll tabel di mobile)
- [x] `DetailPage` (`/bpr/:id`): header nasabah + status + aksi Analisis/Memo, 4 kartu metrik, grafik arus kas batang (recharts), gauge skor + 6 faktor dengan progress bar & penjelasan AI per faktor, narasi AI (ringkasan/kekuatan/risiko), rekomendasi plafon/tenor/syarat tambahan, daftar temuan anomali, checklist dokumen, `MonitoringCard`, empty state untuk draft tanpa transaksi
- [x] `MemoPage` (`/bpr/:id/memo`): letterhead memorandum 7 bagian, tiap bagian dapat diedit (textarea auto-resize), autosave debounce + blur, status Menyimpan/Tersimpan/Gagal (dengan tombol coba lagi), badge "Diedit analis" per bagian & header, tombol "Pakai teks awal", catatan analis autosave, panel keputusan sticky: alasan wajib (validasi inline "Alasan keputusan wajib diisi."), Setujui/Tolak, status keputusan + alasan + waktu, draft dinonaktifkan dengan pemberitahuan
- [x] `MonitoringCard`: tombol **Simulasikan Bulan ke-6**, peringatan dini + metrik omzet/laba/penurunan, status sudah disimulasikan
- [x] Aset `frontend/public/samples/catatan-penjualan.jpg` (catatan penjualan tulisan tangan Dapur Bu Rina, 900×1120 JPEG)
- [x] `npm run build` (`tsc --noEmit && vite build`) sukses; hanya peringatan ukuran chunk recharts (>500 KB), bukan error

## Fase 5 — Verifikasi browser end-to-end (headless Chrome/CDP)

- [x] `/umkm` empty state, kirim foto contoh, bubble gambar tampil, balasan Pendamping, kirim teks dokumen via Enter, kartu kesiapan muncul (skor 70, plafon Rp25 jt, tenor 12 bln, 4 langkah)
- [x] Auto-scroll chat mencapai dasar; tombol **Kirim ke BPR** terlihat & dapat diklik; banner "Pengajuan terkirim ke BPR" + toast
- [x] Dashboard menampilkan 3 baris (Dapur Bu Rina Diajukan, Sari 48 + 2 risiko tinggi, Dedi 85) dan statistik benar
- [x] Detail Dapur Bu Rina: grafik (4 SVG recharts), skor 70 + 6 faktor + penjelasan, narasi AI setelah **Analisis dengan AI**, rekomendasi Rp25 jt/12 bln
- [x] Generate Credit Memo → halaman memo: edit bagian tersimpan (PATCH, badge "Diedit analis", "Tersimpan"), **Pakai teks awal** mengembalikan teks awal & tersimpan, catatan analis tersimpan via debounce, klik Setujui tanpa alasan memunculkan error inline & status tetap `submitted`, isi alasan → Setujui → status `approved`, alasan + catatan + memo bertahan setelah reload
- [x] Detail Sari Collection: skor 48 "Belum layak", 3 temuan (2 risiko tinggi), rekomendasi belum dapat direkomendasikan, plafon 0; **Simulasikan Bulan ke-6** menampilkan "Arus kas turun 35%..." dengan perubahan metrik; panggilan API kedua idempoten (snapshot & jumlah transaksi sama)
- [x] Reset demo dari halaman BPR → kembali ke `/umkm` kondisi bersih, UUID baru, `localStorage` chat menyesuaikan; ID nasabah stale di `localStorage` direkonsiliasi ke hero baru
- [x] Halaman 404 ramah; mobile 390×844 untuk chat, dashboard, detail, memo tanpa overflow horizontal; konsol browser bersih (tanpa error)

## Fase 6 — Dokumentasi, kebersihan repo, commit

- [x] `README.md`: ringkasan, arsitektur, cara menjalankan, env, API, skenario demo 3 menit, keputusan desain, batasan
- [x] `PROGRESS.md` (file ini)
- [x] `.gitignore` mencakup `.env`, `backend/.env`, `target/`, `node_modules/`, `dist/`, uploads (kecuali `.gitkeep`), log
- [x] Upload uji dibersihkan dari `backend/uploads/` (hanya `.gitkeep`)
- [x] Verifikasi akhir: `docker compose up -d`, `cargo test`, seed/reset, server mode scripted, curl route utama, `npm run build`
- [x] Git commit rapi tanpa secret/artefak (cek `git status` sebelum commit)

## Bonus

- [x] **Simulasi pemantauan setelah pencairan** (`POST /api/applications/:id/monitor-demo`, tabel `monitoring_snapshots`, kartu di detail, peringatan dini + metrik, idempoten)

---

## Yang perlu diisi pengguna

- Untuk mode **live** (opsional — demo berjalan penuh tanpa ini): isi `LLM_API_KEY` dan `LLM_MODEL` (serta `LLM_PROVIDER`, dan `LLM_BASE_URL` bila `openai_compat`) di `backend/.env`, lalu ubah `DEMO_MODE=live`. Tidak ada nama model yang di-hardcode; kegagalan LLM otomatis fallback ke konten scripted/canned.
- Bila memakai Postgres lain/port lain, sesuaikan `DATABASE_URL` di `backend/.env` dan `POSTGRES_PORT` di root `.env`.

## Catatan / batasan yang diketahui

- Peringatan build Vite tentang chunk >500 KB (recharts) bersifat kosmetik.
- Reset demo membuat UUID baru; `localStorage['siapkredit.chat_applicant']` lama dibersihkan/direkonsiliasi otomatis.
- Simulasi pemantauan menambah 56 hari transaksi sehingga metrik & skor di halaman detail ikut dihitung ulang (skor Sari turun dari 48 menjadi 34 setelah simulasi) — perilaku yang diharapkan dari "data pemantauan masuk ke perhitungan ulang".
- Uji otomatis backend: 12 unit test (`cargo test`); tidak ada test suite browser otomatis yang di-commit (verifikasi UI dilakukan manual via CDP headless dan didokumentasikan di atas).
