import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { AdaptiveSheet } from '@/components/AdaptiveSheet';
import { parseRupiahInput } from '@/lib/format';

interface ManualTransactionSheetProps {
    open: boolean;
    onClose: () => void;
    walletId: string;
}

export function ManualTransactionSheet({ open, onClose, walletId }: ManualTransactionSheetProps) {
    const form = useForm({
        type: 'expense' as 'income' | 'expense',
        amount: '',
        description: '',
    });

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        const amount = parseRupiahInput(form.data.amount, false);
        if (!amount || amount <= 0) {
            form.setError('amount', 'Nominal wajib lebih dari 0.');
            return;
        }
        form.transform((data) => ({
            type: data.type,
            amount,
            description: data.description.trim(),
        }));
        form.post(`/wallets/${walletId}/transactions`, {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                onClose();
            },
        });
    };

    return (
        <AdaptiveSheet
            open={open}
            onClose={onClose}
            title="Catat Mutasi Manual"
            subtitle="Gunakan hanya untuk transaksi tunai atau di luar notifikasi email."
        >
            <form onSubmit={handleSubmit} className="flex flex-col gap-4">
                <div className="grid grid-cols-2 gap-2 rounded-xl border border-white/[0.08] bg-[#0B0B0D] p-1">
                    <button
                        type="button"
                        onClick={() => form.setData('type', 'income')}
                        className={`min-h-[44px] rounded-lg text-sm font-medium transition-colors duration-150 ${
                            form.data.type === 'income'
                                ? 'bg-[#6F9E83]/15 text-[#6F9E83]'
                                : 'text-[#A1A1AA] hover:text-[#F4F4F5]'
                        }`}
                    >
                        Masuk
                    </button>
                    <button
                        type="button"
                        onClick={() => form.setData('type', 'expense')}
                        className={`min-h-[44px] rounded-lg text-sm font-medium transition-colors duration-150 ${
                            form.data.type === 'expense'
                                ? 'bg-[#C2786B]/15 text-[#C2786B]'
                                : 'text-[#A1A1AA] hover:text-[#F4F4F5]'
                        }`}
                    >
                        Keluar
                    </button>
                </div>

                <div>
                    <label htmlFor="manual-amount" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Nominal (Rp)
                    </label>
                    <input
                        id="manual-amount"
                        type="text"
                        inputMode="numeric"
                        required
                        value={form.data.amount}
                        onChange={(e) => form.setData('amount', e.target.value)}
                        placeholder="150000"
                        className="tabular-nums min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    {form.errors.amount && <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.amount}</p>}
                </div>

                <div>
                    <label htmlFor="manual-desc" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Deskripsi
                    </label>
                    <input
                        id="manual-desc"
                        type="text"
                        required
                        value={form.data.description}
                        onChange={(e) => form.setData('description', e.target.value)}
                        placeholder="Setor tunai atau pembelian keperluan rumah"
                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    {form.errors.description && (
                        <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.description}</p>
                    )}
                </div>

                <button
                    type="submit"
                    disabled={form.processing}
                    className="mt-2 min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98] disabled:opacity-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40"
                >
                    {form.processing ? 'Menyimpan...' : 'Simpan Mutasi'}
                </button>
            </form>
        </AdaptiveSheet>
    );
}
