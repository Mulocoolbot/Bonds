# Bonds — Technical Specification

## 1. Stack & Arsitektur

- **Backend**: Laravel Rust (`v0.x` beta, Axum + Tokio).
- **Database**: PostgreSQL 19 (satu database bersama untuk konsistensi saldo dan mutasi real-time antar kolaborator).
- **Frontend**: Inertia.js + React + TypeScript + Tailwind CSS + Vite + Three.js (`@react-three/fiber` / `@react-three/drei` untuk aset `.glb` di `public/models/`).
- **Ingesti Email**: Cloudflare Email Worker (`workers/superbank-email-worker/`) meneruskan notifikasi email Superbank yang terverifikasi ke endpoint webhook `POST /webhooks/superbank/email` dengan tanda tangan HMAC-SHA256.
- **Sinkronisasi Real-Time**: Private WebSocket / Reverb channel `wallet.{wallet_id}` memicu Inertia partial reload (`wallet`, `transactions`) setelah mutasi manual, adjustment, impor, atau ingesti webhook.

## 2. Kontrak Tipe Nominal & Running Balance Ledger

- Seluruh nominal uang wajib bertipe **`i64`** di Rust dan **`BIGINT`** di PostgreSQL dalam satuan **Rupiah utuh (`Rp`)**.
- **Dilarang keras** memakai `f32`, `f64`, `FLOAT`, `DOUBLE PRECISION`, `NUMERIC`, atau `DECIMAL` untuk penyimpanan maupun kalkulasi nominal/saldo.
- Formatting tampilan (`Rp 1.250.000`) hanya dilakukan di layer presentasi frontend memakai `Intl.NumberFormat('id-ID')` dengan `font-variant-numeric: tabular-nums`.
- **Rumus Running Balance Ledger**:

```sql
initial_balance + COALESCE(SUM(
  CASE
    WHEN type = 'income'     THEN amount
    WHEN type = 'expense'    THEN -amount
    WHEN type = 'adjustment' THEN amount
  END
), 0)
```

- **Invarian tanda nominal** (ditegakkan oleh `CHECK` constraint PostgreSQL dan validasi Rust):
  - `income`: `amount > 0`
  - `expense`: `amount > 0`
  - `adjustment`: `amount <> 0` (`i64` bertanda positif atau negatif; saat rekonsiliasi target saldo, server menghitung `delta = target_balance - current_balance` secara atomik di dalam transaksi DB dan menolak `delta == 0`).

## 3. Skema Final PostgreSQL (6 Tabel)

```sql
CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE users (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  name VARCHAR(120) NOT NULL,
  email VARCHAR(255) NOT NULL UNIQUE CHECK (email = LOWER(BTRIM(email))),
  password_hash TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE wallets (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  name VARCHAR(120) NOT NULL,
  owner_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
  initial_balance BIGINT NOT NULL DEFAULT 0,
  account_identifier VARCHAR(64) NULL UNIQUE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_wallets_owner_id ON wallets(owner_id);

CREATE TABLE wallet_members (
  wallet_id UUID NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role VARCHAR(16) NOT NULL CHECK (role IN ('owner', 'contributor')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  PRIMARY KEY (wallet_id, user_id)
);

CREATE INDEX idx_wallet_members_user_id ON wallet_members(user_id);
CREATE UNIQUE INDEX uq_wallet_members_single_owner
  ON wallet_members(wallet_id)
  WHERE role = 'owner';

CREATE TABLE wallet_invitations (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  wallet_id UUID NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
  email VARCHAR(255) NOT NULL CHECK (email = LOWER(BTRIM(email))),
  token_hash CHAR(64) NOT NULL UNIQUE,
  invited_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at TIMESTAMPTZ NOT NULL,
  accepted_at TIMESTAMPTZ NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CHECK (expires_at > created_at)
);

CREATE INDEX idx_wallet_invitations_wallet_email
  ON wallet_invitations(wallet_id, email);
CREATE UNIQUE INDEX uq_wallet_invitations_pending
  ON wallet_invitations(wallet_id, email)
  WHERE accepted_at IS NULL;

CREATE TABLE transactions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  wallet_id UUID NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
  recorded_by UUID NULL REFERENCES users(id) ON DELETE SET NULL,
  type VARCHAR(16) NOT NULL CHECK (type IN ('income', 'expense', 'adjustment')),
  amount BIGINT NOT NULL,
  description TEXT NOT NULL,
  source VARCHAR(16) NOT NULL CHECK (source IN ('manual', 'email', 'webhook')),
  external_ref VARCHAR(191) NULL UNIQUE,
  transacted_at TIMESTAMPTZ NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT chk_transactions_amount_sign CHECK (
    (type IN ('income', 'expense') AND amount > 0)
    OR (type = 'adjustment' AND amount <> 0)
  )
);

CREATE INDEX idx_transactions_wallet_transacted
  ON transactions(wallet_id, transacted_at DESC, created_at DESC);
CREATE INDEX idx_transactions_wallet_type
  ON transactions(wallet_id, type);
CREATE INDEX idx_transactions_recorded_by
  ON transactions(recorded_by)
  WHERE recorded_by IS NOT NULL;

CREATE TABLE raw_email_logs (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  wallet_id UUID NULL REFERENCES wallets(id) ON DELETE SET NULL,
  sender VARCHAR(320) NOT NULL,
  subject TEXT NOT NULL,
  raw_headers JSONB NOT NULL,
  raw_body TEXT NOT NULL,
  parse_status VARCHAR(24) NOT NULL CHECK (parse_status IN ('received', 'parsed', 'duplicate', 'ignored', 'failed')),
  parse_error TEXT NULL,
  received_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_raw_email_logs_wallet_received
  ON raw_email_logs(wallet_id, received_at DESC);
CREATE INDEX idx_raw_email_logs_status_received
  ON raw_email_logs(parse_status, received_at DESC);
```

Catatan skema:
- `wallet_members` memakai `PRIMARY KEY (wallet_id, user_id)` yang otomatis menegakkan `UNIQUE (wallet_id, user_id)`.
- `wallet_invitations.token_hash` menyimpan digest SHA-256 hex (64 karakter lowercase); token mentah hanya dikirim via email dan tidak pernah disimpan di database.
- `transactions.recorded_by` bernilai `NULL` untuk pencatatan otomatis dari webhook/email sistem.

## 4. Kontrak Rute HTTP & Inertia

| Domain | Method | Path | Guard / Auth | Input Utama | Output / Efek |
| --- | --- | --- | --- | --- | --- |
| Auth | `GET` | `/login` | guest | - | Inertia `Auth/Login` |
| Auth | `POST` | `/login` | guest | `email`, `password`, `remember?` | Verifikasi Argon2/bcrypt, regenerate session, redirect `/wallets` |
| Auth | `GET` | `/register` | guest | - | Inertia `Auth/Register` |
| Auth | `POST` | `/register` | guest | `name`, `email`, `password`, `password_confirmation` | Buat `users`, normalisasi email lowercase, login, redirect `/wallets` |
| Auth | `POST` | `/logout` | auth | - | Hapus session & CSRF token, redirect `/login` |
| Wallets | `GET` | `/` | auth | - | Redirect ke `/wallets` (guest -> `/login`) |
| Wallets | `GET` | `/wallets` | auth | - | Inertia `Wallets/Index` berisi daftar wallet member + saldo running balance |
| Wallets | `POST` | `/wallets` | auth | `name`, `initial_balance` (`i64`), `account_identifier?` | Transaksi DB: insert `wallets` + `wallet_members (role='owner')` |
| Wallets | `GET` | `/wallets/{wallet}` | auth + member | `type?`, `source?`, `q?`, `cursor?` | Inertia `Wallets/Show` berisi saldo, ringkasan masuk/keluar, ledger paginated, members, pending invitations |
| Wallets | `PATCH` | `/wallets/{wallet}` | auth + owner | `name?`, `account_identifier?` | Update metadata wallet, broadcast event |
| Wallets | `DELETE` | `/wallets/{wallet}` | auth + owner | - | Hapus wallet (cascade), redirect `/wallets` |
| Transactions | `GET` | `/wallets/{wallet}/transactions` | auth + member | `range` (`7H`\|`1B`\|`1T`\|`MAX`), `type` (`all`\|`income`\|`expense`\|`adjustment`) | JSON summary saldo, agregasi harian area/cashflow, dan daftar mutasi terfilter |
| Transactions | `POST` | `/wallets/{wallet}/transactions` | auth + member | `type` (`income`\|`expense`), `amount` (`i64 > 0`), `description`, `transacted_at` | Insert `transactions` dengan `source='manual'`, `recorded_by=auth.id`, broadcast |
| Transactions | `PATCH` | `/wallets/{wallet}/transactions/{transaction}` | auth + member | `type?`, `amount?`, `description?`, `transacted_at?` | Update transaksi manual milik wallet tersebut, broadcast |
| Transactions | `DELETE` | `/wallets/{wallet}/transactions/{transaction}` | auth + member | - | Hapus transaksi, broadcast |
| Adjustments | `POST` | `/wallets/{wallet}/adjust-balance` | auth + member | `target_balance` (`i64`), `note?` | Kunci baris wallet `FOR UPDATE`, hitung `delta = target_balance - current_balance`; jika `0` tidak menulis baris baru, jika non-nol insert `type='adjustment'` `amount=delta` `source='manual'` |
| Invitations | `POST` | `/wallets/{wallet}/invitations` | auth + owner | `email` | Generate token CSPRNG 32-byte, simpan SHA-256 `token_hash`, kirim email via queue |
| Invitations | `GET` | `/invitations/{token}` | public | `token` path | Validasi hash + expiry + `accepted_at IS NULL`, render 3 kondisi akun (`register_required`, `login_required`, `ready_to_accept`/`email_mismatch`) |
| Invitations | `POST` | `/invitations/{token}/register` | guest | `name`, `password`, `password_confirmation` | Registrasi terkunci ke email undangan dan klaim atomik dalam 1 transaksi DB |
| Invitations | `POST` | `/invitations/{token}/accept` | auth | `token` path | Cocokkan email user login == email undangan (`403` jika beda), update atomik anti-race, insert `contributor`, redirect `/wallets/{wallet}` |
| Invitations | `POST` | `/invitations/{token}/decline` | auth | `token` path | Cocokkan email user login == email undangan (`403` jika beda), hapus undangan pending |
| Invitations | `DELETE` | `/wallets/{wallet}/invitations/{invitation}` | auth + owner | - | Revoke undangan pending |
| Invitations | `POST` | `/wallets/{wallet}/invitations/{invitation}/resend` | auth + owner | - | Rotasi token + perpanjang `expires_at` 48 jam, antre ulang email undangan |
| Members | `GET` | `/wallets/{wallet}/members` | auth + member | - | JSON daftar anggota aktif dan undangan pending (tanpa `token_hash`) |
| Members | `DELETE` | `/wallets/{wallet}/members/{user}` | auth + owner | - | Hapus contributor (owner tidak dapat dihapus lewat endpoint ini) |
| Webhook | `POST` | `/api/webhooks/email/inbound` | HMAC-SHA256 | headers `X-Bonds-Signature`, `X-Bonds-Timestamp`, body JSON email raw (`sender`, `subject`, `headers`, `body`, `html_body?`) | Verifikasi HMAC constant-time & skew `<= 300s`, arsip ke `raw_email_logs`, validasi 3 lapis (SPF/DKIM/domain -> filter mutasi -> match `account_identifier`), insert idempoten via `external_ref` (`source='webhook'`, `recorded_by=NULL`) |
| Email Logs | `GET` | `/wallets/{wallet}/email-logs` | auth + owner | `status?`, `cursor?` | Inertia/JSON riwayat `raw_email_logs` wallet untuk audit |
| Imports | `POST` | `/wallets/{wallet}/transactions/import` | auth + member | multipart file CSV/PDF + `mode?` (`preview`\|`commit`) | Parse nominal ke `i64` tanpa float, deduplikasi via `external_ref = 'import:' \|\| sha256(...)`, `source='manual'` |

## 5. Struktur Direktori Proyek

```text
Bonds/
├── Cargo.toml
├── build.rs
├── package.json
├── vite.config.ts
├── .env.example
├── SPEC.md
├── database/
│   └── migrations/
│       ├── 0001_create_users.sql
│       ├── 0002_create_wallets.sql
│       ├── 0003_create_wallet_members.sql
│       ├── 0004_create_wallet_invitations.sql
│       ├── 0005_create_transactions.sql
│       └── 0006_create_raw_email_logs.sql
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── app.rs
│   ├── models/
│   │   ├── mod.rs
│   │   ├── user.rs
│   │   ├── wallet.rs
│   │   ├── wallet_member.rs
│   │   ├── wallet_invitation.rs
│   │   ├── transaction.rs
│   │   └── raw_email_log.rs
│   ├── http/
│   │   ├── mod.rs
│   │   ├── routes/
│   │   │   ├── mod.rs
│   │   │   ├── web.rs
│   │   │   └── webhooks.rs
│   │   ├── middleware/
│   │   │   ├── mod.rs
│   │   │   ├── wallet_member.rs
│   │   │   └── webhook_signature.rs
│   │   └── handlers/
│   │       ├── mod.rs
│   │       ├── auth.rs
│   │       ├── wallets.rs
│   │       ├── transactions.rs
│   │       ├── adjustments.rs
│   │       ├── invitations.rs
│   │       ├── imports.rs
│   │       └── superbank_webhook.rs
│   └── services/
│       ├── mod.rs
│       ├── ledger.rs
│       ├── superbank_parser.rs
│       ├── statement_importer.rs
│       └── invitation_mailer.rs
├── resources/
│   ├── views/
│   │   └── app.html
│   └── js/
│       ├── app.tsx
│       ├── types/
│       ├── layouts/
│       ├── components/
│       │   ├── BalanceHero.tsx
│       │   ├── LedgerTable.tsx
│       │   └── VaultScene3D.tsx
│       └── pages/
│           ├── Auth/
│           ├── Wallets/
│           └── Invitations/
├── workers/
│   └── superbank-email-worker/
│       ├── wrangler.toml
│       ├── package.json
│       └── src/
│           └── index.ts
├── public/
│   └── models/
│       └── vault-emblem.glb
└── tests/
    ├── ledger_balance_tests.rs
    ├── superbank_parser_tests.rs
    ├── webhook_signature_tests.rs
    └── wallet_flow_tests.rs
```

## 6. Token Desain UI Monokrom Editorial

| Token | Nilai | Penggunaan |
| --- | --- | --- |
| `--color-obsidian` | `#0B0B0D` | Canvas utama aplikasi (60%) |
| `--color-surface` | `#141417` | Panel, tabel ledger, kartu wallet (30%) |
| `--color-elevated` | `#1C1C21` | Modal, dropdown, state hover baris |
| `--color-border-hairline` | `rgba(255, 255, 255, 0.08)` | Garis batas `1px` struktural |
| `--color-text-primary` | `#F4F4F5` | Teks utama, saldo, heading |
| `--color-text-muted` | `#A1A1AA` | Label sekunder, timestamp, metadata |
| `--color-income` | `#6F9E83` | Muted sage — pemasukan (`income`) & delta positif |
| `--color-expense` | `#C2786B` | Muted terracotta — pengeluaran (`expense`) & delta negatif |

Standar visual & interaksi:
- **Tipografi**: heading `tracking-tight` (`-0.02em`), body `15px`–`16px` `leading-relaxed`, seluruh angka/saldo/mutasi wajib `tabular-nums` (`font-variant-numeric: tabular-nums`).
- **Anti-Slop**: dilarang gradien ungu/indigo/neon, shadow glow, overuse `backdrop-blur`, grid 3-kolom simetris repetitif, emoji sebagai ikon UI, serta placeholder `Lorem ipsum` / `John Doe`.
- **4-State Coverage**: setiap view/widget data wajib memiliki populated state, structural skeleton loading, empty state dengan CTA langsung, dan inline error state dengan aksi pemulihan.
- **Ergonomi & Kode**: transisi `150ms ease-out`, `hover`, `active:scale-[0.98]`, `disabled:opacity-50`, `focus-visible:ring-2`, target sentuh mobile minimal `44px x 44px`, komponen modular `< 150` baris, TypeScript ketat tanpa `any`.

## 7. Pemetaan Skill & Rules Antigravity (Tahap 2A – 5)

Workspace `.agent/rules/` dan `.agent/skills/` belum tersedia saat Tahap 1; seluruh pemetaan memakai rule dan skill global yang terdeteksi di lingkungan Antigravity IDE ini.

| Tahap | Fokus | Skill / Rule Aktif |
| --- | --- | --- |
| 2A (Backend) | Laravel Rust, Axum, Tokio, migrasi PostgreSQL, ledger `i64` | `create-a-backend`, `context7-mcp`, `auth` |
| 2B (Kolaborasi) | Auth session, undangan email token hash, mail queue, real-time sync | `auth`, `workflow`, `context7-mcp` |
| 2C (Webhook Superbank) | Cloudflare Email Worker, HMAC, SPF/DKIM, parser idempoten, impor CSV/PDF | `create-a-backend`, `context7-mcp`, `client-side-security` |
| 2D (UI/UX & 3D) | Inertia + React + Tailwind monokrom editorial, `.glb` Blender | `anti-slop-frontend` (rule `always_on` + skill), `react-best-practices`, `modern-web-guidance`, `blender-creation` |
| 3 (Security Audit) | Audit HMAC/replay, CSRF, session/cookie, XSS, authz IDOR, SQLi | `client-side-security`, `cookie-debugging`, `code-review` |
| 4 (Blackbox E2E) | Verifikasi browser end-to-end, network, console, a11y, LCP | `verification`, `chrome-devtools`, `a11y-debugging`, `debug-optimize-lcp`, `browse` |
| 5 (Pre-Commit Audit) | Review diff akhir, kebersihan kode, anti-slop, keamanan sebelum commit | `code-review`, `anti-slop-frontend`, `verification` |
