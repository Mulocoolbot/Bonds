import { Head, Link, router, useForm } from '@inertiajs/react';
import { Mail, Plus, RefreshCw, Trash2, UserPlus, XCircle } from 'lucide-react';
import { type FormEvent, useEffect, useState } from 'react';
import { CreateWalletSheet } from '@/components/sheets/CreateWalletSheet';
import { InviteMemberSheet } from '@/components/sheets/InviteMemberSheet';
import { usePrivacyMode } from '@/hooks/usePrivacyMode';
import { AppShell } from '@/layouts/AppShell';
import { emailStatusMeta, formatDateTimeWib, formatRupiah } from '@/lib/format';
import type { EmailLogSummary, WalletMembersPayload, WalletRole, WalletSummary } from '@/types/bonds';

interface WalletsIndexProps {
    wallets: WalletSummary[];
    activeWallet: WalletSummary | null;
    activeRole: WalletRole | null;
    membersPayload: WalletMembersPayload | null;
    recentLogs: EmailLogSummary[];
}

export default function WalletsIndex({
    wallets,
    activeWallet,
    activeRole,
    membersPayload,
    recentLogs,
}: WalletsIndexProps) {
    const [masked] = usePrivacyMode();
    const [createOpen, setCreateOpen] = useState(false);
    const [inviteOpen, setInviteOpen] = useState(false);
    const [confirmDelete, setConfirmDelete] = useState(false);

    const isOwner = activeRole === 'owner';

    const editForm = useForm({
        name: activeWallet?.name ?? '',
        account_identifier: activeWallet?.account_identifier ?? '',
    });

    useEffect(() => {
        editForm.setData({
            name: activeWallet?.name ?? '',
            account_identifier: activeWallet?.account_identifier ?? '',
        });
        setConfirmDelete(false);
    }, [activeWallet?.id, activeWallet?.name, activeWallet?.account_identifier]);

    const handleSaveWallet = (event: FormEvent) => {
        event.preventDefault();
        if (!activeWallet || !isOwner) {
            return;
        }
        editForm.transform((data) => ({
            name: data.name.trim(),
            account_identifier: data.account_identifier.trim() || null,
        }));
        editForm.patch(`/wallets/${activeWallet.id}`, { preserveScroll: true });
    };

    const handleResend = (invitationId: string) => {
        if (!activeWallet) {
            return;
        }
        router.post(`/wallets/${activeWallet.id}/invitations/${invitationId}/resend`, {}, { preserveScroll: true });
    };

    const handleRevoke = (invitationId: string) => {
        if (!activeWallet) {
            return;
        }
        router.delete(`/wallets/${activeWallet.id}/invitations/${invitationId}`, { preserveScroll: true });
    };

    const handleRemoveMember = (memberId: string) => {
        if (!activeWallet) {
            return;
        }
        router.delete(`/wallets/${activeWallet.id}/members/${memberId}`, { preserveScroll: true });
    };

    const handleDeleteWallet = () => {
        if (!activeWallet) {
            return;
        }
        router.delete(`/wallets/${activeWallet.id}`);
    };

    return (
        <AppShell active="wallets">
            <Head title="Dompet — Bonds" />

            <header className="mb-6 flex items-center justify-between gap-3">
                <div>
                    <h1 className="text-2xl font-semibold tracking-tight text-[#F4F4F5]">Dompet</h1>
                    <p className="mt-0.5 text-sm text-[#A1A1AA]">
                        Kelola identitas rekening Superbank dan kolaborator.
                    </p>
                </div>
                <button
                    type="button"
                    onClick={() => setCreateOpen(true)}
                    className="inline-flex min-h-[44px] items-center gap-2 rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98]"
                >
                    <Plus className="h-4 w-4" strokeWidth={1.75} />
                    <span>Buat Dompet</span>
                </button>
            </header>

            {wallets.length === 0 || !activeWallet ? (
                <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-8 text-center">
                    <p className="text-sm text-[#A1A1AA]">Anda belum memiliki atau bergabung ke dompet mana pun.</p>
                </section>
            ) : (
                <div className="grid gap-6 lg:grid-cols-12">
                    <aside className="flex flex-col gap-2 lg:col-span-4">
                        {wallets.map((wallet) => {
                            const selected = wallet.id === activeWallet.id;
                            return (
                                <Link
                                    key={wallet.id}
                                    href={`/wallets/${wallet.id}`}
                                    className={`rounded-2xl border p-4 transition-colors duration-150 ${
                                        selected
                                            ? 'border-white/20 bg-[#1C1C21]'
                                            : 'border-white/[0.08] bg-[#141417] hover:bg-[#1C1C21]/70'
                                    }`}
                                >
                                    <div className="flex items-center justify-between gap-2">
                                        <span className="truncate text-sm font-semibold text-[#F4F4F5]">
                                            {wallet.name}
                                        </span>
                                        <span className="text-[11px] uppercase tracking-wider text-[#A1A1AA]">
                                            {wallet.role === 'owner' ? 'Host' : 'Anggota'}
                                        </span>
                                    </div>
                                    <p className="tabular-nums mt-1.5 text-base font-semibold text-[#F4F4F5]">
                                        {formatRupiah(wallet.current_balance, { masked })}
                                    </p>
                                    <p className="mt-1 text-xs text-[#A1A1AA]">
                                        {wallet.account_identifier
                                            ? `Superbank · ${wallet.account_identifier}`
                                            : 'ID rekening belum diatur'}
                                    </p>
                                </Link>
                            );
                        })}
                    </aside>

                    <div className="flex flex-col gap-5 lg:col-span-8">
                        <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
                            <h2 className="text-sm font-semibold text-[#F4F4F5]">Pengaturan Dompet</h2>
                            <form onSubmit={handleSaveWallet} className="mt-4 flex flex-col gap-4">
                                <div>
                                    <label htmlFor="edit-wallet-name" className="mb-1.5 block text-xs text-[#A1A1AA]">
                                        Nama dompet
                                    </label>
                                    <input
                                        id="edit-wallet-name"
                                        type="text"
                                        disabled={!isOwner}
                                        value={editForm.data.name}
                                        onChange={(e) => editForm.setData('name', e.target.value)}
                                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] disabled:opacity-60"
                                    />
                                    {editForm.errors.name && (
                                        <p className="mt-1 text-xs text-[#C2786B]">{editForm.errors.name}</p>
                                    )}
                                </div>
                                <div>
                                    <label htmlFor="edit-account-id" className="mb-1.5 block text-xs text-[#A1A1AA]">
                                        Identitas rekening Superbank (4 digit akhir / nama Saku)
                                    </label>
                                    <input
                                        id="edit-account-id"
                                        type="text"
                                        disabled={!isOwner}
                                        value={editForm.data.account_identifier}
                                        onChange={(e) => editForm.setData('account_identifier', e.target.value)}
                                        placeholder="4821 atau Saku Utama"
                                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] disabled:opacity-60"
                                    />
                                    {editForm.errors.account_identifier && (
                                        <p className="mt-1 text-xs text-[#C2786B]">
                                            {editForm.errors.account_identifier}
                                        </p>
                                    )}
                                </div>
                                {isOwner && (
                                    <div className="flex flex-wrap items-center justify-between gap-3">
                                        <button
                                            type="submit"
                                            disabled={editForm.processing}
                                            className="min-h-[44px] rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] hover:bg-white disabled:opacity-50"
                                        >
                                            {editForm.processing ? 'Menyimpan...' : 'Simpan Perubahan'}
                                        </button>
                                        {confirmDelete ? (
                                            <div className="flex items-center gap-2">
                                                <button
                                                    type="button"
                                                    onClick={handleDeleteWallet}
                                                    className="min-h-[44px] rounded-xl border border-[#C2786B]/40 bg-[#C2786B]/15 px-3.5 text-xs font-semibold text-[#C2786B]"
                                                >
                                                    Ya, Hapus Dompet
                                                </button>
                                                <button
                                                    type="button"
                                                    onClick={() => setConfirmDelete(false)}
                                                    className="min-h-[44px] px-3 text-xs text-[#A1A1AA]"
                                                >
                                                    Batal
                                                </button>
                                            </div>
                                        ) : (
                                            <button
                                                type="button"
                                                onClick={() => setConfirmDelete(true)}
                                                className="inline-flex min-h-[44px] items-center gap-1.5 px-2 text-xs text-[#C2786B] hover:underline"
                                            >
                                                <Trash2 className="h-3.5 w-3.5" strokeWidth={1.75} />
                                                <span>Hapus dompet</span>
                                            </button>
                                        )}
                                    </div>
                                )}
                            </form>
                        </section>

                        <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
                            <header className="mb-4 flex items-center justify-between gap-3">
                                <h2 className="text-sm font-semibold text-[#F4F4F5]">Kolaborator & Undangan</h2>
                                {isOwner && (
                                    <button
                                        type="button"
                                        onClick={() => setInviteOpen(true)}
                                        className="inline-flex min-h-[44px] items-center gap-1.5 rounded-xl border border-white/[0.1] bg-[#1C1C21] px-3.5 text-xs font-medium text-[#F4F4F5] hover:bg-white/[0.08]"
                                    >
                                        <UserPlus className="h-3.5 w-3.5" strokeWidth={1.75} />
                                        <span>Undang Kolaborator</span>
                                    </button>
                                )}
                            </header>

                            <ul className="divide-y divide-white/[0.06]">
                                {(membersPayload?.members ?? []).map((member) => (
                                    <li key={member.user_id} className="flex items-center justify-between gap-3 py-3">
                                        <div className="min-w-0">
                                            <p className="truncate text-sm font-medium text-[#F4F4F5]">{member.name}</p>
                                            <p className="truncate text-xs text-[#A1A1AA]">{member.email}</p>
                                        </div>
                                        <div className="flex items-center gap-2">
                                            <span className="rounded-md border border-white/[0.08] bg-[#0B0B0D] px-2 py-1 text-[11px] text-[#A1A1AA]">
                                                {member.role === 'owner' ? 'Host' : 'Contributor'}
                                            </span>
                                            {isOwner && member.role !== 'owner' && (
                                                <button
                                                    type="button"
                                                    onClick={() => handleRemoveMember(member.user_id)}
                                                    aria-label={`Hapus ${member.name}`}
                                                    className="flex min-h-[44px] min-w-[44px] items-center justify-center rounded-xl text-[#A1A1AA] hover:text-[#C2786B]"
                                                >
                                                    <XCircle className="h-4 w-4" strokeWidth={1.75} />
                                                </button>
                                            )}
                                        </div>
                                    </li>
                                ))}
                            </ul>

                            {(membersPayload?.pending_invitations ?? []).length > 0 && (
                                <div className="mt-5 border-t border-white/[0.08] pt-4">
                                    <p className="mb-2 text-xs font-medium uppercase tracking-wider text-[#A1A1AA]">
                                        Undangan Menunggu
                                    </p>
                                    <ul className="divide-y divide-white/[0.06]">
                                        {(membersPayload?.pending_invitations ?? []).map((inv) => (
                                            <li
                                                key={inv.id}
                                                className="flex flex-wrap items-center justify-between gap-3 py-3"
                                            >
                                                <div className="min-w-0">
                                                    <p className="truncate text-sm text-[#F4F4F5]">{inv.email}</p>
                                                    <p className="text-xs text-[#A1A1AA]">
                                                        Kedaluwarsa {formatDateTimeWib(inv.expires_at)}
                                                    </p>
                                                </div>
                                                {isOwner && (
                                                    <div className="flex items-center gap-2">
                                                        <button
                                                            type="button"
                                                            onClick={() => handleResend(inv.id)}
                                                            className="inline-flex min-h-[44px] items-center gap-1.5 rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3 text-xs font-medium text-[#F4F4F5] hover:bg-[#1C1C21]"
                                                        >
                                                            <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.75} />
                                                            <span>Resend</span>
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() => handleRevoke(inv.id)}
                                                            className="inline-flex min-h-[44px] items-center rounded-xl border border-[#C2786B]/30 px-3 text-xs font-medium text-[#C2786B] hover:bg-[#C2786B]/10"
                                                        >
                                                            Revoke
                                                        </button>
                                                    </div>
                                                )}
                                            </li>
                                        ))}
                                    </ul>
                                </div>
                            )}
                        </section>

                        <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
                            <header className="mb-3 flex items-center gap-2">
                                <Mail className="h-4 w-4 text-[#A1A1AA]" strokeWidth={1.75} />
                                <h2 className="text-sm font-semibold text-[#F4F4F5]">Status Sinkronisasi Email</h2>
                            </header>
                            {recentLogs.length === 0 ? (
                                <p className="text-sm text-[#A1A1AA]">
                                    Belum ada log email Superbank untuk dompet ini.
                                </p>
                            ) : (
                                <ul className="divide-y divide-white/[0.06]">
                                    {recentLogs.map((log) => {
                                        const meta = emailStatusMeta(log.parse_status);
                                        return (
                                            <li key={log.id} className="flex items-center justify-between gap-3 py-3">
                                                <div className="min-w-0">
                                                    <p className="truncate text-sm text-[#F4F4F5]">{log.subject}</p>
                                                    <p className="truncate text-xs text-[#A1A1AA]">
                                                        {formatDateTimeWib(log.received_at)} · {log.sender}
                                                    </p>
                                                </div>
                                                <span
                                                    className={`shrink-0 rounded-md border px-2 py-1 text-[11px] font-medium ${meta.className}`}
                                                >
                                                    {meta.label}
                                                </span>
                                            </li>
                                        );
                                    })}
                                </ul>
                            )}
                        </section>
                    </div>
                </div>
            )}

            <CreateWalletSheet open={createOpen} onClose={() => setCreateOpen(false)} />
            {activeWallet && (
                <InviteMemberSheet
                    open={inviteOpen}
                    onClose={() => setInviteOpen(false)}
                    walletId={activeWallet.id}
                    walletName={activeWallet.name}
                />
            )}
        </AppShell>
    );
}
