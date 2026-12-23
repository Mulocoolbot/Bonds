import { Head, router } from '@inertiajs/react';
import { MoreHorizontal, Plus, Search, Upload } from 'lucide-react';
import { useMemo, useState } from 'react';
import { ImportStatementSheet } from '@/components/sheets/ImportStatementSheet';
import { ManualTransactionSheet } from '@/components/sheets/ManualTransactionSheet';
import { useNavigationLoading } from '@/hooks/useNavigationLoading';
import { usePrivacyMode } from '@/hooks/usePrivacyMode';
import { AppShell } from '@/layouts/AppShell';
import { formatDateGroup, formatRupiah, formatTimeWib, sourceLabel } from '@/lib/format';
import type {
    LedgerQueryResult,
    LedgerRange,
    TransactionFilterType,
    TransactionRecord,
    WalletSummary,
} from '@/types/bonds';

interface TransactionsIndexProps {
    wallets: WalletSummary[];
    activeWallet: WalletSummary | null;
    ledger: LedgerQueryResult | null;
    search: string;
}

const TYPE_CHIPS: Array<{ value: TransactionFilterType; label: string }> = [
    { value: 'all', label: 'Semua' },
    { value: 'income', label: 'Masuk' },
    { value: 'expense', label: 'Keluar' },
    { value: 'adjustment', label: 'Penyesuaian' },
];

const RANGES: LedgerRange[] = ['7H', '1B', '1T', 'MAX'];

export default function TransactionsIndex({
    wallets,
    activeWallet,
    ledger,
    search: initialSearch,
}: TransactionsIndexProps) {
    const [masked] = usePrivacyMode();
    const loading = useNavigationLoading();
    const [searchText, setSearchText] = useState(initialSearch);
    const [menuOpen, setMenuOpen] = useState(false);
    const [importOpen, setImportOpen] = useState(false);
    const [manualOpen, setManualOpen] = useState(false);

    const activeRange = ledger?.range ?? '1B';
    const activeType = ledger?.filter_type ?? 'all';

    const visit = (next: { wallet?: string; range?: LedgerRange; type?: TransactionFilterType }) => {
        if (!activeWallet && !next.wallet) {
            return;
        }
        router.get(
            '/transactions',
            {
                wallet: next.wallet ?? activeWallet?.id,
                range: next.range ?? activeRange,
                type: next.type ?? activeType,
            },
            { preserveScroll: true },
        );
    };

    const grouped = useMemo(() => {
        const needle = searchText.trim().toLowerCase();
        const items = (ledger?.transactions ?? []).filter((tx) =>
            needle ? tx.description.toLowerCase().includes(needle) : true,
        );
        const groups = new Map<string, TransactionRecord[]>();
        for (const tx of items) {
            const key = formatDateGroup(tx.transacted_at);
            const bucket = groups.get(key) ?? [];
            bucket.push(tx);
            groups.set(key, bucket);
        }
        return Array.from(groups.entries());
    }, [ledger?.transactions, searchText]);

    return (
        <AppShell active="transactions">
            <Head title="Mutasi — Bonds" />

            <header className="mb-5 flex items-center justify-between gap-3">
                <div>
                    <h1 className="text-2xl font-semibold tracking-tight text-[#F4F4F5]">Mutasi</h1>
                    <p className="mt-0.5 text-sm text-[#A1A1AA]">
                        {activeWallet ? activeWallet.name : 'Pilih dompet untuk melihat riwayat.'}
                    </p>
                </div>

                {activeWallet && (
                    <div className="relative">
                        <button
                            type="button"
                            onClick={() => setMenuOpen((prev) => !prev)}
                            aria-label="Aksi mutasi lainnya"
                            className="flex min-h-[44px] min-w-[44px] items-center justify-center rounded-xl border border-white/[0.08] bg-[#141417] text-[#A1A1AA] transition-colors duration-150 hover:bg-[#1C1C21] hover:text-[#F4F4F5]"
                        >
                            <MoreHorizontal className="h-4 w-4" strokeWidth={1.75} />
                        </button>
                        {menuOpen && (
                            <div className="absolute right-0 z-20 mt-2 w-52 rounded-xl border border-white/[0.08] bg-[#1C1C21] p-1.5">
                                <button
                                    type="button"
                                    onClick={() => {
                                        setMenuOpen(false);
                                        setImportOpen(true);
                                    }}
                                    className="flex min-h-[44px] w-full items-center gap-2.5 rounded-lg px-3 text-left text-sm text-[#F4F4F5] hover:bg-white/[0.06]"
                                >
                                    <Upload className="h-4 w-4 text-[#A1A1AA]" strokeWidth={1.75} />
                                    <span>Impor CSV / PDF</span>
                                </button>
                                <button
                                    type="button"
                                    onClick={() => {
                                        setMenuOpen(false);
                                        setManualOpen(true);
                                    }}
                                    className="flex min-h-[44px] w-full items-center gap-2.5 rounded-lg px-3 text-left text-sm text-[#F4F4F5] hover:bg-white/[0.06]"
                                >
                                    <Plus className="h-4 w-4 text-[#A1A1AA]" strokeWidth={1.75} />
                                    <span>Catat Manual</span>
                                </button>
                            </div>
                        )}
                    </div>
                )}
            </header>

            {activeWallet && (
                <div className="mb-5 flex flex-col gap-3">
                    <div className="flex flex-wrap items-center gap-2">
                        {wallets.length > 1 && (
                            <select
                                aria-label="Pilih dompet"
                                value={activeWallet.id}
                                onChange={(e) => visit({ wallet: e.target.value })}
                                className="min-h-[44px] rounded-xl border border-white/[0.08] bg-[#141417] px-3 text-sm text-[#F4F4F5] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            >
                                {wallets.map((w) => (
                                    <option key={w.id} value={w.id}>
                                        {w.name}
                                    </option>
                                ))}
                            </select>
                        )}
                        <div className="relative min-w-0 flex-1">
                            <Search
                                className="pointer-events-none absolute top-1/2 left-3.5 h-4 w-4 -translate-y-1/2 text-[#A1A1AA]"
                                strokeWidth={1.75}
                            />
                            <input
                                type="search"
                                value={searchText}
                                onChange={(e) => setSearchText(e.target.value)}
                                placeholder="Cari deskripsi mutasi..."
                                className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#141417] pr-3.5 pl-10 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            />
                        </div>
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex flex-wrap gap-1.5">
                            {TYPE_CHIPS.map((chip) => (
                                <button
                                    key={chip.value}
                                    type="button"
                                    onClick={() => visit({ type: chip.value })}
                                    className={`min-h-[44px] rounded-full border px-3.5 text-xs font-medium transition-colors duration-150 ${
                                        activeType === chip.value
                                            ? 'border-white/20 bg-[#F4F4F5] text-[#0B0B0D]'
                                            : 'border-white/[0.08] bg-[#141417] text-[#A1A1AA] hover:text-[#F4F4F5]'
                                    }`}
                                >
                                    {chip.label}
                                </button>
                            ))}
                        </div>
                        <div className="flex gap-1 rounded-xl border border-white/[0.08] bg-[#141417] p-1">
                            {RANGES.map((range) => (
                                <button
                                    key={range}
                                    type="button"
                                    onClick={() => visit({ range })}
                                    className={`min-h-[44px] rounded-lg px-2.5 text-xs font-semibold transition-colors duration-150 ${
                                        activeRange === range
                                            ? 'bg-[#1C1C21] text-[#F4F4F5]'
                                            : 'text-[#A1A1AA] hover:text-[#F4F4F5]'
                                    }`}
                                >
                                    {range}
                                </button>
                            ))}
                        </div>
                    </div>
                </div>
            )}

            {loading ? (
                <div className="space-y-3" aria-busy="true">
                    <div className="h-24 animate-pulse rounded-2xl bg-[#141417]" />
                    <div className="h-24 animate-pulse rounded-2xl bg-[#141417]" />
                </div>
            ) : !activeWallet ? (
                <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-8 text-center">
                    <p className="text-sm text-[#A1A1AA]">Buat dompet terlebih dahulu di tab Dompet.</p>
                </section>
            ) : grouped.length === 0 ? (
                <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-8 text-center">
                    <p className="text-sm font-medium text-[#F4F4F5]">Tidak ada mutasi pada filter ini</p>
                    <p className="mt-1 text-sm text-[#A1A1AA]">
                        Coba ubah rentang waktu atau impor file mutasi CSV/PDF.
                    </p>
                </section>
            ) : (
                <div className="flex flex-col gap-5">
                    {grouped.map(([dateLabel, items]) => (
                        <section key={dateLabel}>
                            <h2 className="mb-2 text-xs font-medium uppercase tracking-wider text-[#A1A1AA]">
                                {dateLabel}
                            </h2>
                            <ul className="divide-y divide-white/[0.06] rounded-2xl border border-white/[0.08] bg-[#141417] px-4">
                                {items.map((tx) => {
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
                                                <div className="mt-1 flex flex-wrap items-center gap-2 text-xs text-[#A1A1AA]">
                                                    <span>{formatTimeWib(tx.transacted_at)}</span>
                                                    <span className="rounded-md border border-white/[0.08] bg-[#1C1C21] px-2 py-0.5 text-[11px] text-[#A1A1AA]">
                                                        {sourceLabel(tx)}
                                                    </span>
                                                </div>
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
                        </section>
                    ))}
                </div>
            )}

            {activeWallet && (
                <>
                    <ImportStatementSheet
                        open={importOpen}
                        onClose={() => setImportOpen(false)}
                        walletId={activeWallet.id}
                    />
                    <ManualTransactionSheet
                        open={manualOpen}
                        onClose={() => setManualOpen(false)}
                        walletId={activeWallet.id}
                    />
                </>
            )}
        </AppShell>
    );
}
