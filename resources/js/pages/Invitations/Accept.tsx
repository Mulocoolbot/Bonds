import { Head, Link, router, useForm } from '@inertiajs/react';
import { LogOut } from 'lucide-react';
import type { FormEvent } from 'react';
import { InvitationPass3D } from '@/components/three/InvitationPass3D';
import type { InvitationConfirmation } from '@/types/bonds';

interface AcceptProps {
    invitation: InvitationConfirmation;
}

export default function Accept({ invitation }: AcceptProps) {
    const basePath = typeof window !== 'undefined' ? window.location.pathname.replace(/\/+$/, '') : '';

    const regForm = useForm({
        name: '',
        password: '',
        password_confirmation: '',
    });

    const handleRegister = (event: FormEvent) => {
        event.preventDefault();
        regForm.post(`${basePath}/register`);
    };

    const handleAccept = () => {
        router.post(`${basePath}/accept`);
    };

    const handleDecline = () => {
        router.post(`${basePath}/decline`);
    };

    const handleLogout = () => {
        router.post('/logout');
    };

    return (
        <>
            <Head title="Undangan Kolaborasi — Bonds" />
            <div className="flex min-h-dvh items-center justify-center bg-[#0B0B0D] px-4 py-10 text-[#F4F4F5]">
                <main className="w-full max-w-md space-y-5">
                    {invitation.valid && invitation.wallet_name && invitation.inviter_name && (
                        <InvitationPass3D walletName={invitation.wallet_name} inviterName={invitation.inviter_name} />
                    )}

                    <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-6">
                        {!invitation.valid || invitation.account_state === 'invalid' ? (
                            <div className="text-center">
                                <h1 className="text-lg font-semibold text-[#F4F4F5]">Undangan tidak valid</h1>
                                <p className="mt-2 text-sm text-[#A1A1AA]">
                                    {invitation.message ??
                                        'Tautan undangan tidak ditemukan, sudah dipakai, atau telah kedaluwarsa.'}
                                </p>
                                <Link
                                    href="/"
                                    className="mt-5 inline-flex min-h-[44px] items-center rounded-xl border border-white/[0.1] px-4 text-sm font-medium text-[#F4F4F5] hover:bg-[#1C1C21]"
                                >
                                    Kembali ke Bonds
                                </Link>
                            </div>
                        ) : invitation.account_state === 'register_required' ? (
                            <form onSubmit={handleRegister} className="flex flex-col gap-4">
                                <div>
                                    <h1 className="text-lg font-semibold tracking-tight text-[#F4F4F5]">
                                        Buat akun untuk bergabung
                                    </h1>
                                    <p className="mt-1 text-sm text-[#A1A1AA]">
                                        {invitation.inviter_name} mengundang Anda ke dompet {invitation.wallet_name}.
                                    </p>
                                </div>

                                <div>
                                    <label htmlFor="inv-email" className="mb-1.5 block text-xs text-[#A1A1AA]">
                                        Email undangan (terkunci)
                                    </label>
                                    <input
                                        id="inv-email"
                                        type="email"
                                        readOnly
                                        value={invitation.email ?? ''}
                                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#A1A1AA]"
                                    />
                                </div>

                                <div>
                                    <label htmlFor="inv-name" className="mb-1.5 block text-xs text-[#A1A1AA]">
                                        Nama lengkap
                                    </label>
                                    <input
                                        id="inv-name"
                                        type="text"
                                        required
                                        value={regForm.data.name}
                                        onChange={(e) => regForm.setData('name', e.target.value)}
                                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5]"
                                    />
                                    {regForm.errors.name && (
                                        <p className="mt-1 text-xs text-[#C2786B]">{regForm.errors.name}</p>
                                    )}
                                </div>

                                <div>
                                    <label htmlFor="inv-password" className="mb-1.5 block text-xs text-[#A1A1AA]">
                                        Kata sandi
                                    </label>
                                    <input
                                        id="inv-password"
                                        type="password"
                                        required
                                        value={regForm.data.password}
                                        onChange={(e) => regForm.setData('password', e.target.value)}
                                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5]"
                                    />
                                    {regForm.errors.password && (
                                        <p className="mt-1 text-xs text-[#C2786B]">{regForm.errors.password}</p>
                                    )}
                                </div>

                                <div>
                                    <label
                                        htmlFor="inv-password-confirm"
                                        className="mb-1.5 block text-xs text-[#A1A1AA]"
                                    >
                                        Konfirmasi kata sandi
                                    </label>
                                    <input
                                        id="inv-password-confirm"
                                        type="password"
                                        required
                                        value={regForm.data.password_confirmation}
                                        onChange={(e) => regForm.setData('password_confirmation', e.target.value)}
                                        className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5]"
                                    />
                                </div>

                                <button
                                    type="submit"
                                    disabled={regForm.processing}
                                    className="min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] hover:bg-white disabled:opacity-50"
                                >
                                    {regForm.processing ? 'Memproses...' : 'Daftar & Gabung'}
                                </button>
                            </form>
                        ) : invitation.account_state === 'login_required' ? (
                            <div className="space-y-4">
                                <div>
                                    <h1 className="text-lg font-semibold tracking-tight text-[#F4F4F5]">
                                        Masuk untuk menerima undangan
                                    </h1>
                                    <p className="mt-1.5 text-sm text-[#A1A1AA]">
                                        Akun <span className="text-[#F4F4F5]">{invitation.email}</span> sudah terdaftar.
                                        Masuk untuk bergabung ke dompet {invitation.wallet_name}.
                                    </p>
                                </div>
                                <Link
                                    href={invitation.login_url ?? '/login'}
                                    className="flex min-h-[44px] w-full items-center justify-center rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] hover:bg-white"
                                >
                                    Masuk ke Akun
                                </Link>
                            </div>
                        ) : invitation.account_state === 'email_mismatch' ? (
                            <div className="space-y-4">
                                <div>
                                    <h1 className="text-lg font-semibold tracking-tight text-[#F4F4F5]">
                                        Email akun tidak cocok
                                    </h1>
                                    <p className="mt-1.5 text-sm text-[#A1A1AA]">
                                        Anda masuk sebagai{' '}
                                        <span className="text-[#F4F4F5]">{invitation.current_user_email}</span>,
                                        sedangkan undangan ini ditujukan untuk{' '}
                                        <span className="text-[#F4F4F5]">{invitation.email}</span>.
                                    </p>
                                </div>
                                <button
                                    type="button"
                                    disabled
                                    className="min-h-[44px] w-full rounded-xl bg-white/10 px-4 text-sm font-semibold text-[#A1A1AA] opacity-60"
                                >
                                    Terima Undangan
                                </button>
                                <button
                                    type="button"
                                    onClick={handleLogout}
                                    className="inline-flex min-h-[44px] w-full items-center justify-center gap-2 rounded-xl border border-white/[0.1] bg-[#0B0B0D] px-4 text-sm font-medium text-[#F4F4F5] hover:bg-[#1C1C21]"
                                >
                                    <LogOut className="h-4 w-4" strokeWidth={1.75} />
                                    <span>Keluar untuk Ganti Akun</span>
                                </button>
                            </div>
                        ) : (
                            <div className="space-y-4">
                                <div>
                                    <h1 className="text-lg font-semibold tracking-tight text-[#F4F4F5]">
                                        Bergabung ke {invitation.wallet_name}
                                    </h1>
                                    <p className="mt-1.5 text-sm text-[#A1A1AA]">
                                        {invitation.inviter_name} mengundang Anda sebagai kontributor untuk memantau dan
                                        menyesuaikan saldo bersama.
                                    </p>
                                </div>
                                <div className="flex flex-col gap-2 sm:flex-row">
                                    <button
                                        type="button"
                                        onClick={handleAccept}
                                        className="min-h-[44px] flex-1 rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] hover:bg-white active:scale-[0.98]"
                                    >
                                        Terima Undangan
                                    </button>
                                    <button
                                        type="button"
                                        onClick={handleDecline}
                                        className="min-h-[44px] rounded-xl border border-white/[0.1] px-4 text-sm font-medium text-[#A1A1AA] hover:bg-[#1C1C21] hover:text-[#F4F4F5]"
                                    >
                                        Tolak
                                    </button>
                                </div>
                            </div>
                        )}
                    </section>
                </main>
            </div>
        </>
    );
}
