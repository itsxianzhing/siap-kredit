# SiapKredit — AI Companion UMKM & Credit Analyst Copilot untuk BPR

Demo aplikasi web untuk mempercepat kesiapan kredit UMKM:

- **Agent 1 — Pendamping UMKM** (`/umkm`): chat ala WhatsApp, bisa membaca foto catatan penjualan, mencatat profil & transaksi usaha, menampilkan **Kartu Kesiapan Kredit** (skor, kemampuan angsuran, saran plafon, kelengkapan dokumen, langkah berikutnya), lalu mengirim pengajuan ke BPR.
- **Agent 2 — Analis Kredit BPR** (`/bpr`): dashboard pengajuan (polling 3 detik), halaman detail dengan grafik arus kas, skor 0–100 yang dapat dijelaskan (6 faktor berbobot + penjelasan AI per faktor), temuan anomali, rekomendasi plafon/tenor, **credit memo** yang dapat diedit, panel **keputusan manusia** (setujui/tolak + alasan wajib), dan fitur bonus **simulasi pemantauan bulan ke-6**.

Prinsip utama: **LLM talks, code calculates.** Semua angka (omzet, biaya, laba, kemampuan angsuran, rasio, skor, plafon, tenor, anomali, peringatan dini) dihitung oleh mesin aturan deterministik di Rust (`finance.rs`, `scoring.rs`, `anomalies.rs`) dan diuji unit. LLM hanya menggali data, menjelaskan angka, dan menyusun draft narasi/memo; **LLM tidak pernah menyetujui kredit**.

Stack: Rust (Axum + sqlx runtime queries + PostgreSQL 16), React 18 + Vite + TypeScript + Tailwind + komponen bergaya shadcn/ui buatan sendiri, Docker Compose (hanya Postgres). Tanpa auth, tanpa websocket.

---

## Struktur repositori

```
.
├── docker-compose.yml          # postgres:16 saja
├── .env                        # (lokal, git-ignored) override POSTGRES_PORT
├── backend/
│   ├── .env.example            # contoh konfigurasi
│   ├── .env                    # (lokal, git-ignored) salinan dengan DEMO_MODE=scripted
│   ├── Cargo.toml / Cargo.lock
│   ├── migrations/0001_init.sql
│   ├── uploads/                # foto nasabah (hanya .gitkeep yang di-commit)
│   └── src/
│       ├── main.rs             # bin server: migrasi otomatis + serve API/SPA
│       ├── bin/seed.rs         # bin seed: reset + isi data demo
│       ├── config.rs           # pembacaan env
│       ├── db.rs               # pool + migrasi sqlx
│       ├── models.rs           # bentuk DB/JSON (Application, MemoDocument, dll.)
│       ├── finance.rs          # matematika keuangan deterministik
│       ├── scoring.rs          # skor 6 faktor + rekomendasi plafon/tenor
│       ├── anomalies.rs        # deteksi anomali transaksi
│       ├── fixtures.rs         # data uji/demo Dapur Bu Rina, Sari, Dedi
│       ├── engine.rs           # orkestrasi DB → angka → view API
│       ├── prompts.rs          # system prompt & prompt terstruktur
│       ├── scripted.rs         # mode scripted + fallback canned
│       ├── seed.rs             # logika seed/reset
│       ├── error.rs            # error JSON ramah berbahasa Indonesia
│       ├── llm/                # trait LlmClient, Anthropic, OpenAI-compatible
│       └── routes/             # health, chat, applications, demo
└── frontend/
    ├── public/samples/catatan-penjualan.jpg
    └── src/
        ├── main.tsx / App.tsx  # router, React Query, ErrorBoundary, 404, Toaster
        ├── lib/                # api, types, format Rupiah (Intl id-ID), theme, storage
        ├── components/ui/      # button, badge, card, input, textarea, skeleton, table
        ├── components/         # AppShell, ScoreGauge, ReadinessCard, CashflowChart, ...
        └── pages/              # ChatPage, DashboardPage, DetailPage, MemoPage
```

---

## Menjalankan aplikasi

Prasyarat: Docker (Compose v2), Rust toolchain stabil (edition 2021), Node.js 20+ dan npm.

### 1. Database

```bash
docker compose up -d
```

Konfigurasi default di `docker-compose.yml` mempublikasikan Postgres ke `5432`. Jika port `5432` sudah terpakai di mesin Anda, buat file `.env` di root repo (git-ignored):

```dotenv
POSTGRES_PORT=5433
```

lalu sesuaikan `DATABASE_URL` di `backend/.env` ke port tersebut. Data tersimpan di volume `siapkredit_pgdata`; `docker compose down` tidak menghapus data, `docker compose down -v` menghapusnya.

### 2. Backend

```bash
cp backend/.env.example backend/.env
# edit backend/.env bila perlu (mis. DATABASE_URL, DEMO_MODE)

cd backend
cargo run --bin seed      # reset + isi 3 nasabah demo (migrasi berjalan otomatis)
cargo run --bin server    # default http://localhost:8080
```

Migrasi SQLx berjalan otomatis saat `server` atau `seed` start. Server juga bisa dijalankan dari root repo: `cargo run --manifest-path backend/Cargo.toml --bin server` (otomatis `chdir` ke `backend/` agar `.env`, `uploads/`, dan `../frontend/dist` tetap mengarah benar).

> Tanpa Langkah 3 (`npm run build`), server hanya melayani API (`/api/*`) dan `/uploads/*`. Jalankan Vite dev server untuk UI, atau build frontend agar bisa diakses langsung dari `:8080`.

### 3. Frontend

```bash
cd frontend
npm install
npm run build             # tsc --noEmit && vite build → ../frontend/dist (disajikan server di :8080)
# atau untuk pengembangan:
npm run dev               # http://localhost:5173, proxy /api & /uploads ke :8080
```

Buka `http://localhost:8080` (atau `http://localhost:5173` saat dev). Tidak ada login.

### 4. Reset data demo

- Tombol **Reset demo** di kanan atas (memanggil `POST /api/demo/reset`, membersihkan cache React Query & state chat, lalu kembali ke `/umkm`).
- Atau dari terminal: `curl -X POST http://localhost:8080/api/demo/reset`.
- Atau `cd backend && cargo run --bin seed`.

Seed membuat (urut `created_at DESC`, jadi Dapur Bu Rina tampil paling atas):

| Nasabah | Usaha | Status awal | Skor | Catatan |
|---|---|---|---|---|
| Bu Rina — **Dapur Bu Rina** (hero) | Katering rumahan, Sumedang | `draft` | belum ada | Belum ada transaksi/dokumen; diisi lewat chat (foto contoh). Pengajuan Rp30 jt, tenor 12 bln |
| Ibu Sari — **Sari Collection** | Fashion online, Bandung | `submitted` | 48 — Belum layak | 2 temuan risiko tinggi (plafon 0, tenor 6) |
| Pak Dedi — **Toko Kelontong Pak Dedi** | Toko kelontong, Garut | `submitted` | 85 — Layak | Bersih tanpa temuan; plafon disarankan Rp25 jt, tenor 12 |

Semua UUID dibuat acak saat seed/reset; frontend memilih nasabah chat dari `localStorage['siapkredit.chat_applicant']` bila masih ada di daftar, jika tidak memilih pengajuan terbaru.

---

## Variabel lingkungan (`backend/.env.example`)

```dotenv
DATABASE_URL="postgres://siapkredit:siapkredit@localhost:5432/siapkredit"
PORT="8080"
DEMO_MODE="live"            # "live" | "scripted"
LLM_PROVIDER="anthropic"    # "anthropic" | "openai_compat"
LLM_MODEL=""                # I will set it; never hardcode a model name
LLM_API_KEY=""
LLM_BASE_URL=""             # only for openai_compat (e.g. OpenAI, or Gemini's OpenAI-compatible endpoint)
UPLOAD_DIR="./uploads"
FRONTEND_DIST="../frontend/dist"
```

- `DEMO_MODE=scripted` — tidak memanggil LLM sama sekali; percakapan hero di-replay dan menulis data DB yang sama seperti tool live (profil usaha, 28 hari transaksi hero dari fixture, dokumen dari teks/chat, kartu kesiapan, analisis, memo).
- `DEMO_MODE=live` — memanggil LLM dengan tool loop. Isi `LLM_API_KEY` dan `LLM_MODEL` (tidak ada nama model yang di-hardcode). Untuk `LLM_PROVIDER=openai_compat` isi juga `LLM_BASE_URL` (mis. `https://api.openai.com/v1`).
- Jika `LLM_API_KEY`/`LLM_MODEL` kosong atau tidak valid, server tetap start dan **otomatis jatuh ke konten scripted/canned**; kegagalan LLM saat live (timeout, error jaringan, output tidak bisa diparse) juga fallback tanpa error mentah ke pengguna.
- Timeout setiap request LLM 25 detik; tool loop maksimal 6 langkah; structured output memakai forced single tool call dengan JSON Schema dari `schemars` dan retry sekali bila hasil tidak dapat diparse. Logging detail request/response di level `DEBUG` (`RUST_LOG=siapkredit=debug`).

Catatan: di mesin pengembangan ini Postgres sistem sudah memakai `127.0.0.1:5432`, sehingga file lokal (git-ignored) memakai `POSTGRES_PORT=5433` di root `.env` dan `DATABASE_URL=...:5433/...` di `backend/.env`. `backend/.env.example` tetap memakai port default `5432`.

---

## API

Semua error dikembalikan sebagai JSON `{ "error": "pesan ramah berbahasa Indonesia" }` dengan status HTTP yang sesuai (400/404/409/422/500/502); tidak ada panic/stack trace ke UI. Body JSON tidak valid juga menjadi error JSON ramah.

| Method | Path | Fungsi |
|---|---|---|
| GET | `/api/health` | Cek service + database + mode demo |
| POST | `/api/chat` | Pesan chat (`applicant_id`, `message`, opsional `image_base64` data URL/Base64 + `image_mime`). Di mode scripted menjalankan alur hero; di live menjalankan LLM + tools. Mengembalikan `reply` dan `readiness_card` bila ada |
| GET | `/api/applicants/:id/messages` | Riwayat pesan, `application_id`, `status`, `readiness_card` |
| GET | `/api/applications` | Daftar pengajuan (untuk dashboard; `score`, `flag_count`, `high_flag_count`, dll.) |
| GET | `/api/applications/:id` | Detail lengkap: `applicant`, `finance`, `scoring`, `flags`, `documents`, `recommendation`, `analysis`, `monitoring`, `application` (termasuk `memo`, `analyst_note`, `decision_reason`) |
| POST | `/api/applications/:id/submit` | Kirim draft ke BPR (`draft` → `submitted`; idempoten bila sudah submitted) |
| POST | `/api/applications/:id/analyze` | Hitung ulang angka deterministik + simpan narasi AI (live) atau canned (scripted); mengembalikan detail |
| POST | `/api/applications/:id/memo` | Susun credit memo (AI/canned) dari analisis; tidak menimpa breakdown skor |
| PATCH | `/api/applications/:id/memo` | Simpan edit memo (`sections: [{key, content}]`, `analyst_note`); flag `edited` per bagian dihitung server (`trim()` vs `original_content`) |
| POST | `/api/applications/:id/decision` | Keputusan manusia (`decision: "approved" | "rejected"`, `reason` wajib tidak kosong, opsional `analyst_note`). Draft tidak dapat diputuskan (409) |
| POST | `/api/applications/:id/monitor-demo` | **Bonus**: simulasi pemantauan bulan ke-6 (idempoten; bila snapshot sudah ada, mengembalikan snapshot yang sama tanpa menyisipkan transaksi lagi) |
| POST | `/api/demo/reset` | Reset ke data seed awal |

File upload disajikan di `/uploads/<file>`; frontend SPA (setelah `npm run build`) disajikan oleh server yang sama dengan fallback ke `index.html`.

### Tools LLM (mode live)

`update_business_profile`, `add_transactions`, `mark_document`, `compute_readiness` — dieksekusi di Rust terhadap Postgres; `compute_readiness` memanggil mesin deterministik dan menyimpan kartu kesiapan ke `applications.readiness`. LLM hanya memilih argumen tool berdasarkan percakapan.

---

## Skenario demo 3 menit

1. **Buka `/umkm`** (tampilan default). Tunjukkan chat kosong dengan tombol **Pakai foto contoh** dan **Mulai cerita usahaku** (mode scripted juga bisa menjawab teks biasa).
2. Klik **Pakai foto contoh** — foto catatan penjualan Dapur Bu Rina terkirim, bubble foto muncul, Pendamping membalas dengan ringkasan 28 hari transaksi dan meminta dokumen (KTP, NIB, NPWP, rekening usaha).
3. Ketik mis. `Saya punya KTP, NIB, NPWP. Rekening usaha belum ada.` lalu Enter — Pendamping membalas, lalu **Kartu Kesiapan Kredit** muncul inline: skor **70/100 "Layak dengan catatan"**, omzet bulanan **Rp27.836.786**, biaya **Rp18.907.500**, laba **Rp8.929.286**, kemampuan angsuran **Rp2.900.000/bln**, saran plafon **Rp25.000.000 tenor 12 bulan**, checklist dokumen (rekening usaha belum ada), dan 4 langkah berikutnya. Tekankan: semua angka dari mesin Rust, bukan dari LLM.
4. Klik **Kirim ke BPR** — status berubah menjadi "Pengajuan terkirim ke BPR"; toast muncul; tombol berubah menjadi banner terkirim.
5. Buka **Tampilan BPR** (`/bpr`) — dashboard dengan 3 pengajuan, kartu ringkasan (Total, Menunggu Keputusan, Disetujui, Ditolak), badge skor & jumlah risiko tinggi; daftar diperbarui otomatis tiap 3 detik (baris baru berkedip).
6. Klik **Dapur Bu Rina** → halaman detail: grafik arus kas, metrik, skor 70 dengan 6 faktor berbobot dan penjelasan per faktor, rekomendasi kredit, kelengkapan dokumen, temuan anomali (0), dan kartu pemantauan bonus. Klik **Analisis dengan AI** untuk menampilkan/menyegarkan narasi eksekutif, kekuatan, dan risiko (di mode scripted memakai narasi canned yang angkanya konsisten).
7. Klik **Generate Credit Memo** → halaman memo: dokumen memorandum 7 bagian. Edit satu paragraf → status "Menyimpan..." lalu "Tersimpan", badge **Diedit analis** muncul, tombol **Pakai teks awal** tersedia. Tambahkan catatan analis (autosave). Isi alasan keputusan lalu klik **Setujui** (atau **Tolak**); coba klik tanpa alasan dulu untuk menunjukkan validasi inline "Alasan keputusan wajib diisi." Setelah disetujui, status di memo dan dashboard berubah menjadi **Disetujui**.
8. Kembali ke dashboard, buka **Sari Collection** → skor **48 "Belum layak"** dengan 2 temuan risiko tinggi (lonjakan pendapatan mingguan, setoran bank tanpa keterangan), plafon disarankan **0**, rekomendasi "Belum dapat direkomendasikan" + syarat tambahan. Klik **Simulasikan Bulan ke-6** di kartu Pemantauan Setelah Pencairan → peringatan dini muncul: "Arus kas turun 35% dalam 2 bulan terakhir, pertimbangkan restrukturisasi", angka omzet/laba/penurunan ikut berubah.
9. Kembali ke `/umkm`, klik **Reset demo** untuk mengembalikan data bersih (UUID baru, chat kosong, cache dibersihkan).

---

## Keputusan desain (Decisions)

1. **Monorepo di root repo** (`backend/`, `frontend/`, `docker-compose.yml`) tanpa folder induk tambahan.
2. **Port Postgres**: `docker-compose.yml` memakai `"${POSTGRES_PORT:-5432}:5432"` karena Postgres sistem di mesin demo menempati `5432`; root `.env` (git-ignored) berisi `POSTGRES_PORT=5433` dan `backend/.env` memakai port 5433. Nilai default di `.env.example`, `docker-compose.yml`, dan `config.rs` tetap 5432.
3. **`generate_json<T>` sebagai fungsi bebas** (bukan method trait) karena method async generik tidak object-safe; trait `LlmClient` mengekspos `generate_json_raw` + `chat_with_tools`. Schema JSON diturunkan dari `schemars`.
4. **Aturan tenor & plafon**: tenor disarankan 18 bulan bila pengajuan > Rp40 juta; 6 bulan bila angsuran tenor 12 bulan melebihi kemampuan angsuran; selain itu 12 bulan. Plafon dihitung dari tenor yang disarankan. Untuk Ibu Sari (pengajuan Rp12 jt, kemampuan Rp600 rb/bln) tenor turun ke 6 bulan tetapi angsuran tetap tidak terjangkau → **plafon disarankan 0** (belum dapat direkomendasikan). Untuk Bu Rina, rekomendasi tenor 12 bulan & plafon Rp25 juta meskipun pengajuan Rp30 juta (angsuran pengajuan 95% dari kemampuan; plafon saran menjaga rasio lebih nyaman).
5. **Perhitungan ulang saat pemantauan**: transaksi simulasi 56 hari (omzet 65% dari baseline → turun 35%) disimpan ke tabel `transactions` agar grafik dan metrik di halaman detail ikut ter-update; peringatan dini dihitung mesin anomali/pemantauan. Idempotensi dijaga lewat tabel tambahan **`monitoring_snapshots`** (tidak mengubah kolom `applications` yang ditentukan) — panggilan kedua mengembalikan snapshot yang sama tanpa menyisipkan transaksi lagi. Endpoint diizinkan untuk status apa pun.
6. **Memo vs analisis**: `POST .../memo` tidak menimpa `score_breakdown`/analisis yang tersimpan (analisis dihitung di memori); `POST .../analyze` mereset breakdown dasar lalu menyimpan narasi. Edit memo disimpan lewat `PATCH` dan flag `edited` per bagian dihitung di server dari perbandingan `content.trim()` dengan `original_content.trim()`. Sumber memo: `"scripted"` (canned) atau `"ai"` (live); sumber ini ditampilkan di memo.
7. **Keputusan manusia**: `reason` wajib tidak kosong (error validasi 422); pengajuan berstatus `draft` tidak dapat diputuskan (409); keputusan dapat diubah ulang (re-decide) dan selalu tercatat dengan waktu. AI tidak memiliki jalur untuk memutuskan kredit.
8. **Alur chat & penyimpanan state**: urutan seed menaruh hero terakhir sehingga `created_at DESC` menampilkan Dapur Bu Rina paling atas; ChatPage memilih `localStorage['siapkredit.chat_applicant']` jika masih ada di daftar, jika tidak `applications[0]` (nasabah terbaru). Setelah reset, ID lama hilang → upload/chat memakai ID baru. Gambar dikirim sebagai data URL base64 ke `POST /api/chat`, disimpan ke `uploads/` dengan nama UUID; Vite dev mem-proxy `/uploads` dan `/api` ke `:8080`.
9. **Frontend**: komponen bergaya shadcn/ui ditulis manual (`components/ui`, tanpa CLI shadcn), tanpa alias `@/` (import relatif), font Plus Jakarta Sans di-bundle via `@fontsource-variable/plus-jakarta-sans`, `sonner` untuk toast, `recharts` untuk grafik batang, React Query v5 (`retry: 1`, `refetchOnWindowFocus: false`), polling 3 detik pada chat, messages, dan daftar aplikasi. Skrip build: `tsc --noEmit && vite build`. ErrorBoundary + halaman 404 ramah.
10. **Memo editor**: autosave debounce ~800 ms dan flush saat blur/unmount; bila ada edit baru saat request PATCH sedang berjalan, loop simpan melanjutkan hingga versi terbaru tersimpan (status tetap "Menyimpan..." lalu "Tersimpan"). Panel keputusan menempel di bawah (sticky) dengan ruang bawah yang cukup di konten.
11. **Tanpa auth / websocket** sesuai lingkup demo; CORS longgar (`Any`) untuk kemudahan dev; upload dibatasi tipe gambar (JPG/PNG/WEBP/GIF) dan 10 MB dengan pesan ramah.
12. **Build frontend**: Vite memberi peringatan ukuran chunk >500 KB karena `recharts`; ini peringatan, bukan error.

---

## Pengujian & verifikasi

```bash
# Unit test deterministik (fixture hero, Dedi, Sari, keamanan data kosong)
cd backend && cargo test

# Build frontend + cek tipe
cd frontend && npm run build

# Smoke test API
curl -s http://localhost:8080/api/health
curl -s http://localhost:8080/api/applications
```

Status verifikasi terakhir dan checklist per fase ada di [`PROGRESS.md`](PROGRESS.md).

## Batasan demo

- Data disimpan di Postgres lokal; tidak ada autentikasi/otorisasi, enkripsi khusus, atau isolasi multi-tenant.
- Mode live membutuhkan kredensial LLM yang valid; tanpa itu semua fitur tetap berjalan dengan konten scripted/canned yang konsisten dengan angka mesin.
- Simulasi pemantauan adalah skenario demo (bukan model prediktif produksi).
