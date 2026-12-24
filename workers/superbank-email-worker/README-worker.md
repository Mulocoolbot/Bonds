# Superbank Email Worker

Cloudflare Email Worker untuk menerima notifikasi email Superbank hasil forward dari Gmail Filter, mengekstrak header autentikasi SPF/DKIM serta body teks/HTML, menandatangani payload dengan HMAC-SHA256, dan meneruskannya ke `POST /api/webhooks/email/inbound` pada aplikasi Bonds.

## 1. Deploy Worker

```bash
cd workers/superbank-email-worker
npm install
npx wrangler login
npx wrangler secret put SUPERBANK_WEBHOOK_SECRET
```

Samakan nilai `SUPERBANK_WEBHOOK_SECRET` dengan variabel `.env` pada server Bonds. Perbarui `BONDS_WEBHOOK_URL` di `wrangler.toml`, lalu deploy:

```bash
npx wrangler deploy
```

## 2. Konfigurasi Cloudflare Email Routing

1. Buka Cloudflare Dashboard -> pilih domain Anda -> **Email** -> **Email Routing**.
2. Aktifkan Email Routing dan tambahkan record MX/TXT DNS yang diminta.
3. Buka **Routing Rules** -> **Create address**:
   - Custom address: `superbank@domain-anda.com`
   - Action: **Send to a Worker**
   - Destination: `bonds-superbank-email-worker`
4. Simpan rule.

## 3. Konfigurasi Gmail Filter (Forward Otomatis)

1. Buka Gmail -> **Settings** -> **See all settings** -> **Forwarding and POP/IMAP**.
2. Klik **Add a forwarding address**, masukkan `superbank@domain-anda.com`.
   - Cloudflare Email Worker akan menerima email verifikasi Google; cek log Worker di `npx wrangler tail` untuk menyalin tautan/kode konfirmasi verifikasi.
   - Jangan aktifkan opsi global "Forward a copy of incoming mail" agar hanya email Superbank yang diteruskan.
3. Buka tab **Filters and Blocked Addresses** -> **Create a new filter**:
   - **From**: `(@no-reply.superbank.id OR @superbank.id)`
   - **Does not have the words**: `(OTP OR "kode verifikasi" OR "aktivitas masuk" OR "perangkat baru" OR promo)`
4. Klik **Create filter** -> centang **Forward it to** -> pilih `superbank@domain-anda.com`.
5. Simpan filter.
