# Bonds

Aplikasi web pencatatan tabungan bersama berbasis notifikasi email mutasi bank (fokus awal: Superbank). Saldo berjalan dan riwayat transaksi tersinkronisasi untuk seluruh kolaborator dalam satu database PostgreSQL bersama.

## Arsitektur

- **Backend**: Laravel for Rust (`0.5.0`, Axum + Tokio), session auth, `WalletPolicy`, queue email undangan, dan parser mutasi `BankEmailParser` (`SuperbankParser`).
- **Database**: PostgreSQL 17 dengan 6 tabel inti (`users`, `wallets`, `wallet_members`, `wallet_invitations`, `transactions`, `raw_email_logs`). Seluruh nominal uang bertipe `BIGINT` di PostgreSQL dan `i64` di Rust tanpa floating-point.
- **Rumus Saldo Berjalan**: `initial_balance + SUM(income) - SUM(expense) + SUM(adjustment)` dengan `income`/`expense > 0` dan `adjustment` bertanda non-nol (`SELECT ... FOR UPDATE` saat penyesuaian saldo).
- **Frontend**: Inertia v3, React 19, TypeScript, Tailwind CSS v4, Vite Plus, dan PWA (`vite-plugin-pwa`). Estetika monokrom editorial dark mode (`#0B0B0D`, `#141417`, `#1C1C21`, `#F4F4F5`, sage `#6F9E83`, terracotta `#C2786B`).
- **Email Inbound**: Cloudflare Email Worker (`workers/superbank-email-worker/`) meneruskan email mutasi yang ditandatangani HMAC-SHA256 (`X-Bonds-Signature`, `X-Bonds-Timestamp`) ke `POST /api/webhooks/email/inbound` dengan verifikasi SPF, DKIM, domain pengirim, filter non-transaksi (OTP/promo), dan deduplikasi `external_ref`.
- **3D Hybrid**: React Three Fiber (`VaultCard3D`, `InvitationPass3D`) dengan placeholder prosedural ringan dan fallback kartu CSS monokrom ketika WebGL tidak tersedia atau aset `.glb` belum ditambahkan.

## Prasyarat

- Rust `>= 1.99` dan Cargo
- Node.js `>= 22` dan npm
- PostgreSQL 17 aktif lokal
- Laravel Rust CLI (`laravel`) — opsional, perintah dapat dijalankan lewat `cargo run -- <command>`

## Instalasi Lokal & Migrasi

```bash
cp .env.example .env
# Sesuaikan DATABASE_URL, APP_URL, APP_KEY, konfigurasi mail, dan SUPERBANK_WEBHOOK_SECRET.

npm install
createdb bonds
laravel key:generate
laravel migrate
```

Variabel lingkungan utama pada `.env.example`:

- `APP_URL`, `APP_KEY`
- `DATABASE_URL`
- `MAIL_MAILER`, `MAIL_FROM_ADDRESS`, `RESEND_API_KEY` (default `log` untuk lokal)
- `SUPERBANK_WEBHOOK_SECRET`, `SUPERBANK_ALLOWED_DOMAINS`, `SUPERBANK_DKIM_DOMAINS`
- `SUPERBANK_AUTH_RESULTS_HEADER`, `SUPERBANK_REQUIRE_SPF_PASS`, `SUPERBANK_REQUIRE_DKIM_PASS`, `SUPERBANK_WEBHOOK_MAX_SKEW_SECONDS`

## Menjalankan Aplikasi

```bash
# Server backend + worker queue + Vite dev server sekaligus
npm run dev

# Atau jalankan terpisah
cargo run
cargo run -- queue:work
npm run dev:vite

# Build produksi frontend + PWA
npm run build
```

## Pengujian & Verifikasi

```bash
# Backend Rust (format, lint, unit & integration + security tests)
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend TypeScript & Vite
npx tsc --noEmit
npm run check
npm run build

# Blackbox E2E Playwright (terhadap server lokal aktif & database E2E)
npx playwright install chromium
E2E_BASE_URL=http://127.0.0.1:8010 \
E2E_SERVER_LOG=storage/logs/e2e-server.log \
E2E_WEBHOOK_SECRET=<secret> \
npm run test:e2e
```

## Production & Docker

Bangun image produksi multi-stage (Node 22 build aset Vite + PWA beserta `public/models/*.glb` & `public/draco/*`, Rust compile binary release, runtime Debian slim non-root):

```bash
docker build -t bonds:latest .
```

Variabel lingkungan wajib untuk produksi:

- `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL=https://domain-anda.com` (mengaktifkan flag cookie `Secure` otomatis)
- `APP_KEY` (buat dengan `docker run --rm bonds:latest key:generate`)
- `DATABASE_URL` (PostgreSQL 17)
- `SESSION_DRIVER=database`, `CACHE_STORE=database`, `QUEUE_CONNECTION=database`
- `RATE_LIMIT_ENABLED=true` (ubah ke `false` hanya jika perlu melewati limiter saat pengujian E2E lokal)
- `MAIL_MAILER`, `MAIL_FROM_ADDRESS`, `RESEND_API_KEY`
- `SUPERBANK_WEBHOOK_SECRET`, `SUPERBANK_ALLOWED_DOMAINS`, `SUPERBANK_DKIM_DOMAINS`

Jalankan migrasi database, web server, dan queue worker secara terpisah:

```bash
# Migrasi database
docker run --rm --env-file .env bonds:latest migrate

# Web server (port 8000, healthcheck di GET /health)
docker run -d --name bonds-web -p 8000:8000 --env-file .env bonds:latest

# Queue worker (pengiriman email undangan kolaborator)
docker run -d --name bonds-worker --env-file .env bonds:latest queue:work
```

Endpoint `GET /health` memeriksa koneksi PostgreSQL (`SELECT 1`) dengan timeout 2 detik, mengembalikan `200 OK` (`{"status":"ok","db":"ok"}`) saat sehat atau `503 Service Unavailable` (`{"status":"degraded","db":"error"}`) tanpa membocorkan detail error internal.

## Setup Auto-Sync Superbank

Alur integrasi email otomatis:

`Email Superbank -> Gmail Filter (auto-forward) -> Cloudflare Email Routing -> Cloudflare Email Worker -> POST /api/webhooks/email/inbound`

Panduan konfigurasi `wrangler.toml`, secret HMAC, dan filter Gmail tersedia di [README-worker.md](workers/superbank-email-worker/README-worker.md).

## Mengganti Aset 3D Blender (`.glb`)

Selama file `.glb` belum ada di `public/models/`, Bonds otomatis memakai mesh prosedural ringan (dicek lewat `GET /models/availability.json` tanpa error 404). Untuk memasang aset final:

1. Ikuti checklist ekspor Blender (Principled BSDF, Draco, `< 300-500 KB`, tekstur WebP `<= 1024px`, baked AO) di [BLENDER_EXPORT_SPEC.md](public/models/BLENDER_EXPORT_SPEC.md).
2. Letakkan hasil ekspor di `public/models/vault-card.glb` dan `public/models/invitation-pass.glb`.
3. Pastikan build ulang frontend (`npm run build`) agar service worker ikut mengenali aset bila diperlukan.
