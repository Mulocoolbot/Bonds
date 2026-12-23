import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { AdaptiveSheet } from '@/components/AdaptiveSheet';
import { parseRupiahInput } from '@/lib/format';

interface CreateWalletSheetProps {
    open: boolean;
    onClose: () => void;
}

export function CreateWalletSheet({ open, onClose }: CreateWalletSheetProps) {
    const form = useForm({
        name: '',
        initial_balance: '0',
        account_identifier: '',
    });

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        const parsedBalance = parseRupiahInput(form.data.initial_balance, true) ?? 0;
        form.transform((data) => ({
            name: data.name.trim(),
            initial_balance: parsedBalance,
            account_identifier: data.account_identifier.trim() || null,
        }));
        form.post('/wallets', {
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
            title="Buat Dompet Baru"
            subtitle="Satu dompet dapat dihubungkan ke satu rekening atau Saku Superbank."
        >
            <form onSubmit={handleSubmit} className="flex flex-col gap-4">
                <div>
                    <label htmlFor="wallet-name" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Nama dompet
                    </label>
                    <input
                        id="wallet-name"
                        type="text"
                        required
                        value={form.data.name}
                        onChange={(e) => form.setData('name', e.target.value)}
                        placeholder="Tabungan Liburan"
                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    {form.errors.name && <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.name}</p>}
                </div>

                <div>
                    <label htmlFor="wallet-initial" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Saldo awal (Rp)
                    </label>
                    <input
                        id="wallet-initial"
                        type="text"
                        inputMode="numeric"
                        value={form.data.initial_balance}
                        onChange={(e) => form.setData('initial_balance', e.target.value)}
                        placeholder="0"
                        className="tabular-nums min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    {form.errors.initial_balance && (
                        <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.initial_balance}</p>
                    )}
                </div>

                <div>
                    <label htmlFor="wallet-identifier" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Identitas rekening Superbank (opsional)
                    </label>
                    <input
                        id="wallet-identifier"
                        type="text"
                        value={form.data.account_identifier}
                        onChange={(e) => form.setData('account_identifier', e.target.value)}
                        placeholder="4821 atau Saku Utama"
                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    <p className="mt-1.5 text-xs text-[#A1A1AA]">
                        Isi 4 digit akhir rekening atau nama Saku untuk pencocokan email otomatis.
                    </p>
                    {form.errors.account_identifier && (
                        <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.account_identifier}</p>
                    )}
                </div>

                <button
                    type="submit"
                    disabled={form.processing}
                    className="mt-2 min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98] disabled:opacity-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40"
                >
                    {form.processing ? 'Menyimpan...' : 'Buat Dompet'}
                </button>
            </form>
        </AdaptiveSheet>
    );
}
