import { useForm } from '@inertiajs/react';
import { type FormEvent, useEffect } from 'react';
import { AdaptiveSheet } from '@/components/AdaptiveSheet';
import { formatRupiah, parseRupiahInput } from '@/lib/format';

interface AdjustBalanceSheetProps {
    open: boolean;
    onClose: () => void;
    walletId: string;
    currentBalance: number;
    masked: boolean;
}

export function AdjustBalanceSheet({ open, onClose, walletId, currentBalance, masked }: AdjustBalanceSheetProps) {
    const form = useForm({
        target_balance: String(currentBalance),
        note: '',
    });

    useEffect(() => {
        if (open) {
            form.setData({
                target_balance: String(currentBalance),
                note: '',
            });
            form.clearErrors();
        }
    }, [open, currentBalance]);

    const parsedTarget = parseRupiahInput(form.data.target_balance, true);
    const delta = parsedTarget !== null ? parsedTarget - currentBalance : null;

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        if (parsedTarget === null) {
            form.setError('target_balance', 'Masukkan nominal saldo yang valid.');
            return;
        }
        form.transform((data) => ({
            target_balance: parsedTarget,
            note: data.note.trim() || null,
        }));
        form.post(`/wallets/${walletId}/adjust-balance`, {
            preserveScroll: true,
            onSuccess: () => onClose(),
        });
    };

    return (
        <AdaptiveSheet
            open={open}
            onClose={onClose}
            title="Sesuaikan Saldo"
            subtitle="Selisih dicatat otomatis sebagai entri penyesuaian pada buku besar."
        >
            <form onSubmit={handleSubmit} className="flex flex-col gap-4">
                <div className="rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-4 py-3">
                    <p className="text-xs text-[#A1A1AA]">Saldo tercatat saat ini</p>
                    <p className="tabular-nums mt-0.5 text-base font-semibold text-[#F4F4F5]">
                        {formatRupiah(currentBalance, { masked })}
                    </p>
                </div>

                <div>
                    <label htmlFor="target-balance" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Saldo sebenarnya (Rp)
                    </label>
                    <input
                        id="target-balance"
                        type="text"
                        inputMode="numeric"
                        required
                        value={form.data.target_balance}
                        onChange={(e) => form.setData('target_balance', e.target.value)}
                        className="tabular-nums min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    {delta !== null && (
                        <p
                            className={`tabular-nums mt-1.5 text-xs ${
                                delta > 0 ? 'text-[#6F9E83]' : delta < 0 ? 'text-[#C2786B]' : 'text-[#A1A1AA]'
                            }`}
                        >
                            {delta === 0
                                ? 'Tidak ada selisih saldo.'
                                : `Selisih penyesuaian: ${formatRupiah(delta, { signed: true })}`}
                        </p>
                    )}
                    {form.errors.target_balance && (
                        <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.target_balance}</p>
                    )}
                </div>

                <div>
                    <label htmlFor="adjust-note" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Catatan (opsional)
                    </label>
                    <input
                        id="adjust-note"
                        type="text"
                        value={form.data.note}
                        onChange={(e) => form.setData('note', e.target.value)}
                        placeholder="Penyesuaian saldo"
                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    {form.errors.note && <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.note}</p>}
                </div>

                <button
                    type="submit"
                    disabled={form.processing}
                    className="mt-2 min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98] disabled:opacity-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40"
                >
                    {form.processing ? 'Menyesuaikan...' : 'Simpan Penyesuaian'}
                </button>
            </form>
        </AdaptiveSheet>
    );
}
