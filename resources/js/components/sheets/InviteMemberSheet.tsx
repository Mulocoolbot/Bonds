import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { AdaptiveSheet } from '@/components/AdaptiveSheet';

interface InviteMemberSheetProps {
    open: boolean;
    onClose: () => void;
    walletId: string;
    walletName: string;
}

export function InviteMemberSheet({ open, onClose, walletId, walletName }: InviteMemberSheetProps) {
    const form = useForm({
        email: '',
    });

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        form.post(`/wallets/${walletId}/invitations`, {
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
            title="Undang Kolaborator"
            subtitle={`Tautan undangan berlaku 48 jam untuk dompet ${walletName}.`}
        >
            <form onSubmit={handleSubmit} className="flex flex-col gap-4">
                <div>
                    <label htmlFor="invite-email" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                        Email kolaborator
                    </label>
                    <input
                        id="invite-email"
                        type="email"
                        required
                        value={form.data.email}
                        onChange={(e) => form.setData('email', e.target.value)}
                        placeholder="nama@domain.com"
                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                    />
                    {form.errors.email && <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.email}</p>}
                </div>

                <button
                    type="submit"
                    disabled={form.processing}
                    className="mt-2 min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98] disabled:opacity-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40"
                >
                    {form.processing ? 'Mengirim undangan...' : 'Kirim Undangan'}
                </button>
            </form>
        </AdaptiveSheet>
    );
}
