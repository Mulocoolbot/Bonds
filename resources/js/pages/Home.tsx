import { Head, Link, router } from '@inertiajs/react';
import { Eye, EyeOff, MailCheck, Pencil, Plus, Upload } from 'lucide-react';
import { useState } from 'react';
import { BalanceAreaChart } from '@/components/charts/BalanceAreaChart';
import { CashflowBarChart } from '@/components/charts/CashflowBarChart';
import { AdjustBalanceSheet } from '@/components/sheets/AdjustBalanceSheet';
import { CreateWalletSheet } from '@/components/sheets/CreateWalletSheet';
import { ImportStatementSheet } from '@/components/sheets/ImportStatementSheet';
import { VaultCard3D } from '@/components/three/VaultCard3D';
import { useNavigationLoading } from '@/hooks/useNavigationLoading';
import { usePrivacyMode } from '@/hooks/usePrivacyMode';
import { AppShell } from '@/layouts/AppShell';
import { formatDateTimeWib, formatRupiah, initialsFromName, sourceLabel } from '@/lib/format';
import type {
    EmailLogSummary,
    LedgerQueryResult,
    LedgerRange,
    WalletMembersPayload,
    WalletSummary,
} from '@/types/bonds';

interface HomeProps {
    wallets: WalletSummary[];
    activeWallet: WalletSummary | null;
    ledger: LedgerQueryResult | null;
    members: WalletMembersPayload | null;
    recentLogs: EmailLogSummary[];
}

const RANGES: LedgerRange[] = ['7H', '1B', '1T', 'MAX'];

export default function Home({ wallets, activeWallet, ledger, members, recentLogs }: HomeProps) {
    const [masked, togglePrivacy] = usePrivacyMode();
    const loading = useNavigationLoading();
    const [adjustOpen, setAdjustOpen] = useState(false);
    const [createOpen, setCreateOpen] = useState(false);
    const [importOpen, setImportOpen] = useState(false);

    const activeRange = ledger?.range ?? '1B';
    const memberInitials = (members?.members ?? []).map((member) => initialsFromName(member.name));
    const syncActive = recentLogs.some((log) => log.parse_status === 'parsed');
    const latestTransactions = (ledger?.transactions ?? []).slice(0, 5);

    const switchWallet = (walletId: string) => {
        router.get('/', { wallet: walletId, range: activeRange }, { preserveScroll: true });
    };

    const switchRange = (range: LedgerRange) => {
        if (!activeWallet) {
            return;
        }
        router.get('/', { wallet: activeWallet.id, range }, { preserveScroll: true });
    };

    return (
        <AppShell active="home">
            <Head title="Beranda — Bonds" />

            <header className="mb-6 flex items-center justify-between gap-3">
                <div className="min-w-0 flex-1">
                    {wallets.length > 0 ? (
                        <div className="flex items-center gap-2 overflow-x-auto pb-1">
                            {wallets.map((wallet) => {
                                const selected = wallet.id === activeWallet?.id;
                                return (
                                    <button
                                        key={wallet.id}
                                        type="button"
                                        onClick={() => switchWallet(wallet.id)}
                                        className={`min-h-[44px] shrink-0 rounded-xl border px-3.5 text-sm font-medium transition-all duration-150 active:scale-[0.98] ${
                                            selected
                                                ? 'border-white/20 bg-[#1C1C21] text-[#F4F4F5]'
                                                : 'border-white/[0.08] bg-[#141417] text-[#A1A1AA] hover:text-[#F4F4F5]'
                                        }`}
                                    >
                                        {wallet.name}
                                    </button>
                                );
                            })}
                        </div>
                    ) : (
                        <h1 className="text-xl font-semibold tracking-tight text-[#F4F4F5]">Beranda</h1>
                    )}
                </div>

                <button
                    type="button"
                    onClick={togglePrivacy}
                    aria-label={masked ? 'Tampilkan nominal saldo' : 'Sembunyikan nominal saldo'}
                    className="flex min-h-[44px] min-w-[44px] shrink-0 items-center justify-center rounded-xl border border-white/[0.08] bg-[#141417] text-[#A1A1AA] transition-colors duration-150 hover:bg-[#1C1C21] hover:text-[#F4F4F5]"
                >
                    {masked ? (
                        <EyeOff className="h-4 w-4" strokeWidth={1.75} />
                    ) : (
                        <Eye className="h-4 w-4" strokeWidth={1.75} />
                    )}
                </button>
            </header>

            {!activeWallet || !ledger ? (
                <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-8 text-center">
                    <h2 className="text-lg font-semibold tracking-tight text-[#F4F4F5]">Belum ada dompet tabungan</h2>
                    <p className="mx-auto mt-2 max-w-md text-sm leading-relaxed text-[#A1A1AA]">
                        Buat dompet pertama Anda, lalu hubungkan 4 digit rekening atau nama Saku Superbank agar setiap
                        mutasi masuk tercatat otomatis.
                    </p>
                    <button
                        type="button"
                        onClick={() => setCreateOpen(true)}
                        className="mt-6 inline-flex min-h-[44px] items-center gap-2 rounded-xl bg-[#F4F4F5] px-5 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98]"
                    >
                        <Plus className="h-4 w-4" strokeWidth={1.75} />
                        <span>Buat Dompet Pertama</span>
                    </button>
                </section>
            ) : loading ? (
                <div className="grid gap-6 lg:grid-cols-12" aria-busy="true">
                    <div className="flex flex-col gap-4 lg:col-span-5">
                        <div className="h-48 animate-pulse rounded-2xl bg-[#141417]" />
                        <div className="h-24 animate-pulse rounded-2xl bg-[#141417]" />
                    </div>
                    <div className="flex flex-col gap-4 lg:col-span-7">
                        <div className="h-44 animate-pulse rounded-2xl bg-[#141417]" />
                        <div className="h-44 animate-pulse rounded-2xl bg-[#141417]" />
                    </div>
                </div>
            ) : (
                <>
                    <div className="grid gap-6 lg:grid-cols-12">
                        <div className="flex flex-col gap-4 lg:col-span-5">
                            <VaultCard3D
                                walletName={activeWallet.name}
                                memberInitials={memberInitials.length > 0 ? memberInitials : ['?']}
                                accountIdentifier={activeWallet.account_identifier}
                                syncActive={syncActive}
                            />

                            <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
                                <p className="text-xs font-medium uppercase tracking-wider text-[#A1A1AA]">
                                    Saldo Berjalan
                                </p>
                                <div className="mt-2 flex items-center justify-between gap-3">
                                    <p className="tabular-nums text-3xl font-semibold tracking-tight text-[#F4F4F5]">
                                        {formatRupiah(ledger.summary.current_balance, { masked })}
                                    </p>
                                    <button
                                        type="button"
                                        onClick={() => setAdjustOpen(true)}
                                        aria-label="Sesuaikan saldo"
                                        className="flex min-h-[44px] min-w-[44px] shrink-0 items-center justify-center rounded-xl border border-white/[0.08] bg-[#1C1C21] text-[#A1A1AA] transition-colors duration-150 hover:text-[#F4F4F5] active:scale-[0.98]"
                                    >
                                        <Pencil className="h-4 w-4" strokeWidth={1.75} />
                                    </button>
                                </div>

                                <div className="mt-4 grid grid-cols-4 gap-1.5 rounded-xl border border-white/[0.08] bg-[#0B0B0D] p-1">
                                    {RANGES.map((range) => (
                                        <button
                                            key={range}
                                            type="button"
                                            onClick={() => switchRange(range)}
                                            className={`min-h-[44px] rounded-lg text-xs font-semibold transition-colors duration-150 ${
                                                activeRange === range
                                                    ? 'bg-[#1C1C21] text-[#F4F4F5]'
                                                    : 'text-[#A1A1AA] hover:text-[#F4F4F5]'
                                            }`}
                                        >
                                            {range}
                                        </button>
                                    ))}
                                </div>
                            </section>
                        </div>

                        <div className="flex flex-col gap-4 lg:col-span-7">
                            <BalanceAreaChart
                                series={ledger.daily_series}
                                currentBalance={ledger.summary.current_balance}
                                masked={masked}
                            />
                            <CashflowBarChart series={ledger.daily_series} cashflow={ledger.cashflow} masked={masked} />
                        </div>
                    </div>

                    <section className="mt-6 rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
                        <header className="mb-4 flex items-center justify-between gap-3">
                            <h2 className="text-sm font-semibold text-[#F4F4F5]">Mutasi Terbaru</h2>
                            <Link
                                href={`/transactions?wallet=${activeWallet.id}`}
                                className="text-xs font-medium text-[#A1A1AA] transition-colors hover:text-[#F4F4F5]"
                            >
                                Lihat semua mutasi
                            </Link>
                        </header>

                        {latestTransactions.length === 0 ? (
                            <div className="rounded-xl border border-white/[0.06] bg-[#0B0B0D] p-5">
                                <div className="flex items-start gap-3">
                                    <MailCheck className="mt-0.5 h-5 w-5 shrink-0 text-[#A1A1AA]" strokeWidth={1.75} />
                                    <div className="min-w-0 flex-1">
                                        <h3 className="text-sm font-semibold text-[#F4F4F5]">
                                            Siapkan auto-forward email Superbank
                                        </h3>
                                        <ol className="mt-2 list-decimal space-y-1 pl-4 text-sm leading-relaxed text-[#A1A1AA]">
                                            <li>Atur 4 digit rekening atau nama Saku di tab Dompet.</li>
                                            <li>
                                                Teruskan email notifikasi Superbank dari Gmail ke alamat Cloudflare
                                                Email Routing Anda.
                                            </li>
                                            <li>Mutasi masuk dan keluar akan otomatis tercatat tanpa input ulang.</li>
                                        </ol>
                                        <button
                                            type="button"
                                            onClick={() => setImportOpen(true)}
                                            className="mt-4 inline-flex min-h-[44px] items-center gap-2 rounded-xl border border-white/[0.1] bg-[#141417] px-4 text-sm font-medium text-[#F4F4F5] transition-colors duration-150 hover:bg-[#1C1C21]"
                                        >
                                            <Upload className="h-4 w-4" strokeWidth={1.75} />
                                            <span>Impor Mutasi (CSV/PDF)</span>
                                        </button>
                                    </div>
                                </div>
                            </div>
                        ) : (
                            <ul className="divide-y divide-white/[0.06]">
                                {latestTransactions.map((tx) => {
                                    const signedAmount = tx.type === 'expense' ? -tx.amount : tx.amount;
                                    const amountClass =
                                        tx.type === 'income' || (tx.type === 'adjustment' && tx.amount > 0)
                                            ? 'text-[#6F9E83]'
                                            : tx.type === 'expense' || (tx.type === 'adjustment' && tx.amount < 0)
                                              ? 'text-[#C2786B]'
                                              : 'text-[#F4F4F5]';
                                    return (
                                        <li key={tx.id} className="flex items-center justify-between gap-4 py-3.5">
                                            <div className="min-w-0">
                                                <p className="truncate text-sm font-medium text-[#F4F4F5]">
                                                    {tx.description}
                                                </p>
                                                <p className="mt-0.5 text-xs text-[#A1A1AA]">
                                                    {formatDateTimeWib(tx.transacted_at)} · {sourceLabel(tx)}
                                                </p>
                                            </div>
                                            <span
                                                className={`tabular-nums shrink-0 text-sm font-semibold ${amountClass}`}
                                            >
                                                {formatRupiah(signedAmount, { signed: true, masked })}
                                            </span>
                                        </li>
                                    );
                                })}
                            </ul>
                        )}
                    </section>

                    <AdjustBalanceSheet
                        open={adjustOpen}
                        onClose={() => setAdjustOpen(false)}
                        walletId={activeWallet.id}
                        currentBalance={ledger.summary.current_balance}
                        masked={masked}
                    />
                    <ImportStatementSheet
                        open={importOpen}
                        onClose={() => setImportOpen(false)}
                        walletId={activeWallet.id}
                    />
                </>
            )}

            <CreateWalletSheet open={createOpen} onClose={() => setCreateOpen(false)} />
        </AppShell>
    );
}
