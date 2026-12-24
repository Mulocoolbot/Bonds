import crypto from 'node:crypto';
import fs from 'node:fs';
import { type APIRequestContext, type Browser, type BrowserContext, expect, type Page, test } from '@playwright/test';

const BASE_URL = process.env.E2E_BASE_URL ?? 'http://127.0.0.1:8010';
const SERVER_LOG = process.env.E2E_SERVER_LOG ?? 'storage/logs/e2e-server.log';
const WEBHOOK_SECRET = process.env.E2E_WEBHOOK_SECRET ?? 'e2e-superbank-webhook-secret-0123456789';

const MOBILE_VIEWPORT = { width: 390, height: 844 };
const DESKTOP_VIEWPORT = { width: 1440, height: 900 };

interface ErrorTracker {
    consoleErrors: string[];
    pageErrors: string[];
    assertClean: (label: string) => void;
    clear: () => void;
}

function trackErrors(page: Page): ErrorTracker {
    const consoleErrors: string[] = [];
    const pageErrors: string[] = [];

    page.on('console', (message) => {
        if (message.type() === 'error') {
            consoleErrors.push(message.text());
        }
    });
    page.on('pageerror', (error) => {
        pageErrors.push(String(error));
    });

    return {
        consoleErrors,
        pageErrors,
        assertClean(label: string) {
            expect(pageErrors, `${label}: uncaught page errors`).toEqual([]);
            expect(consoleErrors, `${label}: console errors`).toEqual([]);
        },
        clear() {
            consoleErrors.length = 0;
            pageErrors.length = 0;
        },
    };
}

function currentLogSize(): number {
    try {
        return fs.statSync(SERVER_LOG).size;
    } catch {
        return 0;
    }
}

async function extractInvitePathFromLog(byteOffset: number, recipientEmail: string): Promise<string> {
    const deadline = Date.now() + 8_000;
    const tokenRe = /\/invitations\/([A-Za-z0-9_-]{32,})/g;

    while (Date.now() < deadline) {
        if (fs.existsSync(SERVER_LOG)) {
            const buffer = fs.readFileSync(SERVER_LOG);
            const slice = buffer.subarray(byteOffset).toString('utf8');
            const loweredRecipient = recipientEmail.toLowerCase();
            const searchWindow = slice.toLowerCase().includes(loweredRecipient)
                ? slice.slice(slice.toLowerCase().lastIndexOf(loweredRecipient))
                : slice;

            const matches = [...searchWindow.matchAll(tokenRe)];
            if (matches.length > 0) {
                return `/invitations/${matches[matches.length - 1][1]}`;
            }

            const fallbackMatches = [...slice.matchAll(tokenRe)];
            if (fallbackMatches.length > 0) {
                return `/invitations/${fallbackMatches[fallbackMatches.length - 1][1]}`;
            }
        }
        await new Promise((resolve) => setTimeout(resolve, 150));
    }

    throw new Error(`Invite link for ${recipientEmail} not found in ${SERVER_LOG} after byte ${byteOffset}`);
}

async function sendSignedWebhook(
    request: APIRequestContext,
    payload: Record<string, unknown>,
    timestampSec = Math.floor(Date.now() / 1000),
) {
    const rawBody = JSON.stringify(payload);
    const sig = crypto.createHmac('sha256', WEBHOOK_SECRET).update(`${timestampSec}.${rawBody}`).digest('hex');
    return request.post(`${BASE_URL}/api/webhooks/email/inbound`, {
        headers: {
            'content-type': 'application/json',
            'x-bonds-timestamp': String(timestampSec),
            'x-bonds-signature': `sha256=${sig}`,
        },
        data: rawBody,
    });
}

async function registerUser(page: Page, name: string, email: string, password: string) {
    await page.goto('/register');
    await page.locator('#reg-name').fill(name);
    await page.locator('#reg-email').fill(email);
    await page.locator('#reg-password').fill(password);
    await page.locator('#reg-password-confirm').fill(password);
    await page.getByRole('button', { name: 'Daftar', exact: true }).click();
    await expect(page).toHaveURL(`${BASE_URL}/`);
}

async function createInviteFromWallets(page: Page, email: string): Promise<string> {
    await page.goto('/wallets');
    await page.getByRole('button', { name: 'Undang Kolaborator' }).click();
    const offset = currentLogSize();
    await page.locator('#invite-email').fill(email);
    await page.getByRole('button', { name: 'Kirim Undangan' }).click();
    await expect(page.getByText(email)).toBeVisible();
    return extractInvitePathFromLog(offset, email);
}

test.describe.serial('Bonds Blackbox E2E', () => {
    let hostContext: BrowserContext;
    let hostPage: Page;
    let hostErrors: ErrorTracker;

    let collab1Context: BrowserContext;
    let collab1Page: Page;
    let collab1Errors: ErrorTracker;

    let walletId = '';

    test.beforeAll(async ({ browser }: { browser: Browser }) => {
        hostContext = await browser.newContext({ viewport: MOBILE_VIEWPORT });
        hostPage = await hostContext.newPage();
        hostErrors = trackErrors(hostPage);
    });

    test.afterAll(async () => {
        await collab1Context?.close();
        await hostContext?.close();
    });

    test('TC-01 — Registrasi, Login & Buat Dompet Bersama (390x844)', async () => {
        await registerUser(hostPage, 'Host Bonds', 'host@example.test', 'Str0ngP@ssword!');
        await expect(hostPage.getByText('Belum ada dompet tabungan')).toBeVisible();

        await hostPage.getByRole('button', { name: 'Buat Dompet Pertama' }).click();
        await expect(hostPage.getByRole('dialog', { name: 'Buat Dompet Baru' })).toBeVisible();
        await hostPage.locator('#wallet-name').fill('Tabungan Liburan');
        await hostPage.locator('#wallet-initial').fill('1000000');
        await hostPage.locator('#wallet-identifier').fill('4821');
        await hostPage.getByRole('button', { name: 'Buat Dompet', exact: true }).click();

        await expect(hostPage).toHaveURL(/\/\?wallet=[0-9a-f-]+$/i);
        walletId = new URL(hostPage.url()).searchParams.get('wallet') ?? '';
        expect(walletId).not.toBe('');

        await expect(hostPage.getByRole('button', { name: 'Tabungan Liburan' })).toBeVisible();
        await expect(hostPage.getByText('Rp 1.000.000').first()).toBeVisible();
        hostErrors.assertClean('TC-01');
    });

    test('TC-02 — Invite Collaborator (3 Kondisi Akun), Resend & Revoke', async ({ browser }) => {
        const invitePath1 = await createInviteFromWallets(hostPage, 'collab1@example.test');
        collab1Context = await browser.newContext({ viewport: MOBILE_VIEWPORT });
        collab1Page = await collab1Context.newPage();
        collab1Errors = trackErrors(collab1Page);

        await collab1Page.goto(invitePath1);
        const lockedEmail = collab1Page.locator('#inv-email');
        await expect(lockedEmail).toHaveValue('collab1@example.test');
        await expect(lockedEmail).toHaveAttribute('readonly', '');
        await collab1Page.locator('#inv-name').fill('Collab Satu');
        await collab1Page.locator('#inv-password').fill('Str0ngP@ssword!');
        await collab1Page.locator('#inv-password-confirm').fill('Str0ngP@ssword!');
        await collab1Page.getByRole('button', { name: 'Daftar & Gabung' }).click();

        await expect(collab1Page).toHaveURL(new RegExp(`/\\?wallet=${walletId}`));
        await expect(collab1Page.getByText('Rp 1.000.000').first()).toBeVisible();
        collab1Errors.assertClean('TC-02a collab1');

        const collab2Context = await browser.newContext({ viewport: MOBILE_VIEWPORT });
        const collab2Page = await collab2Context.newPage();
        const collab2Errors = trackErrors(collab2Page);
        await registerUser(collab2Page, 'Collab Dua', 'collab2@example.test', 'Str0ngP@ssword!');
        const logoutStatus = await collab2Page.evaluate(async () => {
            const token = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
            const res = await fetch('/logout', {
                method: 'POST',
                headers: { 'X-CSRF-TOKEN': token },
                credentials: 'same-origin',
            });
            return res.status;
        });
        expect(logoutStatus).toBeLessThan(400);

        const invitePath2 = await createInviteFromWallets(hostPage, 'collab2@example.test');
        await collab2Page.goto(invitePath2);
        await expect(collab2Page.getByText('Masuk untuk menerima undangan')).toBeVisible();
        await collab2Page.getByRole('link', { name: 'Masuk ke Akun' }).click();
        await expect(collab2Page).toHaveURL(/\/login$/);
        await collab2Page.locator('#login-email').fill('collab2@example.test');
        await collab2Page.locator('#login-password').fill('Str0ngP@ssword!');
        await collab2Page.getByRole('button', { name: 'Masuk', exact: true }).click();

        await expect(collab2Page).toHaveURL(`${BASE_URL}${invitePath2}`);
        await collab2Page.getByRole('button', { name: 'Terima Undangan' }).click();
        await expect(collab2Page).toHaveURL(new RegExp(`/\\?wallet=${walletId}`));
        await expect(collab2Page.getByText('Rp 1.000.000').first()).toBeVisible();
        collab2Errors.assertClean('TC-02b collab2');
        await collab2Context.close();

        const strangerContext = await browser.newContext({ viewport: MOBILE_VIEWPORT });
        const strangerPage = await strangerContext.newPage();
        const strangerErrors = trackErrors(strangerPage);
        await registerUser(strangerPage, 'Stranger User', 'stranger@example.test', 'Str0ngP@ssword!');

        const invitePath3 = await createInviteFromWallets(hostPage, 'pending@example.test');
        await strangerPage.goto(invitePath3);
        await expect(strangerPage.getByText('Email akun tidak cocok')).toBeVisible();
        await expect(strangerPage.getByRole('button', { name: 'Terima Undangan' })).toBeDisabled();

        const forbiddenStatus = await strangerPage.evaluate(async (path) => {
            const token = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
            const res = await fetch(`${path}/accept`, {
                method: 'POST',
                headers: { Accept: 'application/json', 'X-CSRF-TOKEN': token },
                credentials: 'same-origin',
            });
            return res.status;
        }, invitePath3);
        expect(forbiddenStatus).toBe(403);
        // Ignore the browser's automatic console error logged for the intentionally provoked HTTP 403 fetch.
        strangerErrors.consoleErrors.length = 0;
        strangerErrors.assertClean('TC-02c stranger');

        await hostPage.goto('/wallets');
        const pendingRow = hostPage.locator('li', { hasText: 'pending@example.test' });
        const resendOffset = currentLogSize();
        await pendingRow.getByRole('button', { name: 'Resend' }).click();
        const invitePath3New = await extractInvitePathFromLog(resendOffset, 'pending@example.test');
        expect(invitePath3New).not.toBe(invitePath3);

        await strangerPage.goto(invitePath3);
        await expect(strangerPage.getByRole('heading', { name: 'Undangan tidak valid' })).toBeVisible();

        await hostPage
            .locator('li', { hasText: 'pending@example.test' })
            .getByRole('button', { name: 'Revoke' })
            .click();
        await expect(hostPage.locator('li', { hasText: 'pending@example.test' })).toHaveCount(0);

        await strangerPage.goto(invitePath3New);
        await expect(strangerPage.getByRole('heading', { name: 'Undangan tidak valid' })).toBeVisible();
        strangerErrors.assertClean('TC-02d revoke');
        await strangerContext.close();

        hostErrors.assertClean('TC-02 host');
    });

    test('TC-03 — Inbound Webhook Superbank (Masuk, Keluar, Duplikat, OTP) & Sync', async ({ request }) => {
        const now = Math.floor(Date.now() / 1000);
        const incomePayload = {
            sender: 'Superbank <no-reply@no-reply.superbank.id>',
            subject: 'Transfer dari Bima Pratama udah masuk',
            headers: {
                'Authentication-Results':
                    'mx.example; spf=pass smtp.mailfrom=ap-southeast-3.amazonses.com; dkim=pass header.i=@no-reply.superbank.id; dmarc=pass header.from=no-reply.superbank.id',
            },
            body: 'Detail Transaksi\nNominal Transfer: Rp 500.000,00\nPengirim: Bima Pratama\nDikirim ke: ****4821\nTanggal & Waktu: 24 Des 2026, 06:10 WIB\nID Transaksi: SBK-E2E-001',
        };
        const expensePayload = {
            sender: 'Superbank <no-reply@no-reply.superbank.id>',
            subject: 'Pembayaran QRIS berhasil',
            headers: {
                'Authentication-Results':
                    'mx.example; spf=pass smtp.mailfrom=ap-southeast-3.amazonses.com; dkim=pass header.i=@no-reply.superbank.id; dmarc=pass header.from=no-reply.superbank.id',
            },
            body: 'Detail Transaksi\nNominal Bayar: Rp 125.000\nPenerima: Kopi Kenangan\nMetode Pembayaran: QRIS\nSumber Dana: ****4821\nTanggal & waktu: 24 Des 2026, 06:15 WIB\nID Transaksi: SBK-E2E-002',
        };
        const otpPayload = {
            sender: 'no-reply@no-reply.superbank.id',
            subject: 'Kode Verifikasi OTP',
            headers: {
                'Authentication-Results':
                    'mx.example; spf=pass smtp.mailfrom=ap-southeast-3.amazonses.com; dkim=pass header.i=@no-reply.superbank.id',
            },
            body: 'Kode OTP Anda adalah 994411. Jangan bagikan kepada siapa pun.',
        };

        const r1 = await sendSignedWebhook(request, incomePayload, now);
        expect(r1.status()).toBe(200);
        expect((await r1.json()).status).toBe('parsed');

        const r2 = await sendSignedWebhook(request, expensePayload, now + 1);
        expect(r2.status()).toBe(200);
        expect((await r2.json()).status).toBe('parsed');

        const r3 = await sendSignedWebhook(request, incomePayload, now + 2);
        expect(r3.status()).toBe(200);
        expect((await r3.json()).status).toBe('duplicate');

        const r4 = await sendSignedWebhook(request, otpPayload, now + 3);
        expect(r4.status()).toBe(200);
        expect((await r4.json()).status).toBe('ignored_non_transaction');

        await hostPage.goto(`/?wallet=${walletId}`);
        await expect(hostPage.getByText('Rp 1.375.000').first()).toBeVisible();
        await expect(hostPage.getByText('Kopi Kenangan').first()).toBeVisible();
        await expect(hostPage.getByText('Bima Pratama').first()).toBeVisible();

        await collab1Page.goto(`/?wallet=${walletId}`);
        await expect(collab1Page.getByText('Rp 1.375.000').first()).toBeVisible();
        await expect(collab1Page.getByText('Kopi Kenangan').first()).toBeVisible();
        await expect(collab1Page.getByText('Bima Pratama').first()).toBeVisible();

        hostErrors.assertClean('TC-03 host');
        collab1Errors.assertClean('TC-03 collab1');
    });

    test('TC-04 — Sesuaikan Saldo (adjustment) & Filter Grafik Rentang Waktu', async () => {
        await hostPage.goto(`/?wallet=${walletId}`);
        await hostPage.getByRole('button', { name: 'Sesuaikan saldo' }).click();
        await expect(hostPage.getByRole('dialog', { name: 'Sesuaikan Saldo' })).toBeVisible();
        await hostPage.locator('#target-balance').fill('1400000');
        await hostPage.locator('#adjust-note').fill('Bunga bulanan Superbank');
        await hostPage.getByRole('button', { name: 'Simpan Penyesuaian' }).click();

        await expect(hostPage.getByText('Rp 1.400.000').first()).toBeVisible();

        for (const range of ['7H', '1B', '1T', 'MAX']) {
            await hostPage.getByRole('button', { name: range, exact: true }).click();
            await expect(hostPage.getByRole('img', { name: 'Grafik area saldo berjalan' })).toBeVisible();
            await expect(hostPage.getByRole('img', { name: 'Grafik batang arus kas masuk dan keluar' })).toBeVisible();
            await expect(hostPage.getByText('Rp 1.400.000').first()).toBeVisible();
        }

        await hostPage.goto(`/transactions?wallet=${walletId}`);
        const adjItem = hostPage.locator('li', { hasText: 'Bunga bulanan Superbank' });
        await expect(adjItem).toBeVisible();
        await expect(adjItem).toContainText('+Rp 25.000');
        await expect(adjItem).toContainText('Penyesuaian');
        hostErrors.assertClean('TC-04');
    });

    test('TC-05 — Mode Privasi, Filter Mutasi, Impor CSV & Input Manual Sekunder', async () => {
        await hostPage.goto(`/?wallet=${walletId}`);
        await hostPage.getByRole('button', { name: 'Sembunyikan nominal saldo' }).click();
        await expect(hostPage.getByText('Rp ••••••').first()).toBeVisible();

        await hostPage.reload();
        await expect(hostPage.getByText('Rp ••••••').first()).toBeVisible();

        await hostPage.getByRole('button', { name: 'Tampilkan nominal saldo' }).click();
        await expect(hostPage.getByText('Rp 1.400.000').first()).toBeVisible();

        await hostPage.goto(`/transactions?wallet=${walletId}`);
        await hostPage.getByRole('button', { name: 'Masuk', exact: true }).click();
        await expect(hostPage.getByText('Bima Pratama').first()).toBeVisible();
        await expect(hostPage.getByText('Kopi Kenangan')).toHaveCount(0);

        await hostPage.getByRole('button', { name: 'Keluar', exact: true }).click();
        await expect(hostPage.getByText('Kopi Kenangan').first()).toBeVisible();
        await expect(hostPage.getByText('Bima Pratama')).toHaveCount(0);

        await hostPage.getByRole('button', { name: 'Penyesuaian', exact: true }).click();
        await expect(hostPage.getByText('Bunga bulanan Superbank').first()).toBeVisible();
        await expect(hostPage.getByText('Kopi Kenangan')).toHaveCount(0);

        await hostPage.getByRole('button', { name: 'Semua', exact: true }).click();

        const firstCsv = Buffer.from(
            'tanggal,deskripsi,tipe,nominal\n2026-12-23 10:00,Bonus Cashback CSV,income,Rp 50.000\n',
        );
        await hostPage.getByRole('button', { name: 'Aksi mutasi lainnya' }).click();
        await hostPage.getByRole('button', { name: 'Impor CSV / PDF' }).click();
        await hostPage.locator('input[type="file"]').setInputFiles({
            name: 'mutasi-1.csv',
            mimeType: 'text/csv',
            buffer: firstCsv,
        });
        await hostPage.getByRole('button', { name: 'Pratinjau File' }).click();
        await expect(hostPage.getByText('1 baris terdeteksi')).toBeVisible();
        await hostPage.getByRole('button', { name: 'Impor Baris Baru' }).click();
        await expect(hostPage.getByText('Bonus Cashback CSV')).toHaveCount(1);

        const secondCsv = Buffer.from(
            'tanggal,deskripsi,tipe,nominal\n' +
                '2026-12-23 10:00,Bonus Cashback CSV,income,Rp 50.000\n' +
                '2026-12-23 11:00,Bayar Parkir CSV,expense,Rp 10.000\n',
        );
        await hostPage.getByRole('button', { name: 'Aksi mutasi lainnya' }).click();
        await hostPage.getByRole('button', { name: 'Impor CSV / PDF' }).click();
        await hostPage.locator('input[type="file"]').setInputFiles({
            name: 'mutasi-2.csv',
            mimeType: 'text/csv',
            buffer: secondCsv,
        });
        await hostPage.getByRole('button', { name: 'Pratinjau File' }).click();
        await expect(hostPage.getByText('2 baris terdeteksi')).toBeVisible();
        await expect(hostPage.getByText('1 duplikat')).toBeVisible();
        await hostPage.getByRole('button', { name: 'Impor Baris Baru' }).click();
        await expect(hostPage.getByText('Bayar Parkir CSV')).toHaveCount(1);
        await expect(hostPage.getByText('Bonus Cashback CSV')).toHaveCount(1);

        await hostPage.getByRole('button', { name: 'Aksi mutasi lainnya' }).click();
        await hostPage.getByRole('button', { name: 'Catat Manual' }).click();
        await hostPage.locator('#manual-amount').fill('20000');
        await hostPage.locator('#manual-desc').fill('Beli Air Mineral');
        await hostPage.getByRole('button', { name: 'Simpan Mutasi' }).click();
        const manualRow = hostPage.locator('li', { hasText: 'Beli Air Mineral' });
        await expect(manualRow).toBeVisible();
        await expect(manualRow).toContainText('-Rp 20.000');

        hostErrors.assertClean('TC-05');
    });

    test('TC-06 — Responsivitas Mobile/Desktop, PWA Manifest & Fallback 3D', async ({ browser, request }) => {
        await hostPage.setViewportSize(MOBILE_VIEWPORT);
        for (const route of [`/?wallet=${walletId}`, `/transactions?wallet=${walletId}`, `/wallets/${walletId}`]) {
            await hostPage.goto(route);
            const overflow = await hostPage.evaluate(() => ({
                scrollWidth: document.documentElement.scrollWidth,
                innerWidth: window.innerWidth,
            }));
            expect(overflow.scrollWidth, `${route} mobile overflow`).toBeLessThanOrEqual(overflow.innerWidth);

            const bottomNav = hostPage.locator('nav[aria-label="Navigasi bawah"]');
            await expect(bottomNav).toBeVisible();
            await expect(hostPage.locator('nav[aria-label="Navigasi utama"]')).toBeHidden();
            await expect(bottomNav.getByRole('link')).toHaveCount(3);

            const navBoxes = await bottomNav
                .getByRole('link')
                .evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().height)));
            for (const h of navBoxes) {
                expect(h, `${route} bottom nav touch target`).toBeGreaterThanOrEqual(44);
            }
        }

        await hostPage.goto(`/?wallet=${walletId}`);
        for (const range of ['7H', '1B', '1T', 'MAX']) {
            const box = await hostPage.getByRole('button', { name: range, exact: true }).boundingBox();
            expect(box && box.height >= 44, `range button ${range} >= 44px`).toBe(true);
        }

        await hostPage.getByRole('button', { name: 'Sesuaikan saldo' }).click();
        const mobileSheet = hostPage.getByRole('dialog', { name: 'Sesuaikan Saldo' }).locator('> div');
        const mobileBox = await mobileSheet.boundingBox();
        expect(mobileBox).not.toBeNull();
        expect((mobileBox?.y ?? 0) + (mobileBox?.height ?? 0)).toBeGreaterThanOrEqual(MOBILE_VIEWPORT.height - 2);
        await hostPage.getByRole('button', { name: 'Tutup', exact: true }).click();

        await hostPage.setViewportSize(DESKTOP_VIEWPORT);
        await hostPage.goto(`/?wallet=${walletId}`);
        await expect(hostPage.locator('nav[aria-label="Navigasi utama"]')).toBeVisible();
        await expect(hostPage.locator('nav[aria-label="Navigasi bawah"]')).toBeHidden();

        const desktopOverflow = await hostPage.evaluate(() => ({
            scrollWidth: document.documentElement.scrollWidth,
            innerWidth: window.innerWidth,
        }));
        expect(desktopOverflow.scrollWidth).toBeLessThanOrEqual(desktopOverflow.innerWidth);

        await hostPage.getByRole('button', { name: 'Sesuaikan saldo' }).click();
        const desktopDrawer = hostPage.getByRole('dialog', { name: 'Sesuaikan Saldo' }).locator('> div');
        const desktopBox = await desktopDrawer.boundingBox();
        expect(desktopBox).not.toBeNull();
        expect(desktopBox?.x ?? 0).toBeGreaterThan(900);
        expect(desktopBox?.height ?? 0).toBeGreaterThanOrEqual(850);
        await hostPage.getByRole('button', { name: 'Tutup', exact: true }).click();

        const manifestRes = await request.get(`${BASE_URL}/manifest.webmanifest`);
        expect(manifestRes.status()).toBe(200);
        const manifest = (await manifestRes.json()) as {
            name: string;
            display: string;
            theme_color: string;
            background_color: string;
        };
        expect(manifest.display).toBe('standalone');
        expect(manifest.name).toBe('Bonds');
        expect(manifest.theme_color).toBe('#0B0B0D');
        expect(manifest.background_color).toBe('#0B0B0D');

        const passInvitePath = await createInviteFromWallets(hostPage, 'pass-check@example.test');
        await hostPage.goto(passInvitePath);
        await expect(hostPage.getByText('Email akun tidak cocok')).toBeVisible();
        hostErrors.assertClean('TC-06 webgl-enabled');

        const noWebglContext = await browser.newContext({ viewport: MOBILE_VIEWPORT });
        const noWebglPage = await noWebglContext.newPage();
        const noWebglErrors = trackErrors(noWebglPage);
        await noWebglPage.addInitScript(() => {
            const origGetContext = Reflect.get(
                HTMLCanvasElement.prototype,
                'getContext',
            ) as HTMLCanvasElement['getContext'];
            HTMLCanvasElement.prototype.getContext = function (
                this: HTMLCanvasElement,
                contextId: string,
                options?: unknown,
            ) {
                if (contextId === 'webgl' || contextId === 'webgl2' || contextId === 'experimental-webgl') {
                    return null;
                }
                return origGetContext.call(this, contextId as '2d', options as CanvasRenderingContext2DSettings);
            } as typeof origGetContext;
        });

        await noWebglPage.goto('/login');
        await noWebglPage.locator('#login-email').fill('host@example.test');
        await noWebglPage.locator('#login-password').fill('Str0ngP@ssword!');
        await noWebglPage.getByRole('button', { name: 'Masuk', exact: true }).click();
        await expect(noWebglPage).toHaveURL(`${BASE_URL}/`);
        await expect(noWebglPage.locator('main').getByText('Tabungan Liburan').first()).toBeVisible();
        await expect(noWebglPage.locator('main').getByText('Bonds', { exact: true }).first()).toBeVisible();
        await expect(noWebglPage.locator('canvas')).toHaveCount(0);

        await noWebglPage.goto(passInvitePath);
        await expect(noWebglPage.getByText('Invitation Pass')).toBeVisible();
        noWebglErrors.assertClean('TC-06 webgl-fallback');
        await noWebglContext.close();
    });
});
