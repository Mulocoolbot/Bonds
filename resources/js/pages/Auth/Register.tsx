import { Head, Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

interface RegisterProps {
    intended?: string | null;
}

export default function Register({ intended }: RegisterProps) {
    const form = useForm({
        name: '',
        email: '',
        password: '',
        password_confirmation: '',
        intended: intended ?? '',
    });

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/register');
    };

    return (
        <>
            <Head title="Daftar — Bonds" />
            <div className="flex min-h-dvh items-center justify-center bg-[#0B0B0D] px-4 py-10 text-[#F4F4F5]">
                <main className="w-full max-w-sm rounded-2xl border border-white/[0.08] bg-[#141417] p-6 md:p-7">
                    <div className="mb-6">
                        <Link href="/" className="text-xs font-medium uppercase tracking-[0.14em] text-[#A1A1AA]">
                            Bonds
                        </Link>
                        <h1 className="mt-2 text-2xl font-semibold tracking-tight text-[#F4F4F5]">Buat akun baru</h1>
                        <p className="mt-1 text-sm text-[#A1A1AA]">Mulai catat tabungan bersama secara otomatis.</p>
                    </div>

                    <form onSubmit={handleSubmit} className="flex flex-col gap-4">
                        <div>
                            <label htmlFor="reg-name" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                                Nama lengkap
                            </label>
                            <input
                                id="reg-name"
                                type="text"
                                autoComplete="name"
                                required
                                value={form.data.name}
                                onChange={(e) => form.setData('name', e.target.value)}
                                className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            />
                            {form.errors.name && <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.name}</p>}
                        </div>

                        <div>
                            <label htmlFor="reg-email" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                                Email
                            </label>
                            <input
                                id="reg-email"
                                type="email"
                                autoComplete="email"
                                required
                                value={form.data.email}
                                onChange={(e) => form.setData('email', e.target.value)}
                                className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            />
                            {form.errors.email && <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.email}</p>}
                        </div>

                        <div>
                            <label htmlFor="reg-password" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                                Kata sandi
                            </label>
                            <input
                                id="reg-password"
                                type="password"
                                autoComplete="new-password"
                                required
                                value={form.data.password}
                                onChange={(e) => form.setData('password', e.target.value)}
                                className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            />
                            {form.errors.password && (
                                <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.password}</p>
                            )}
                        </div>

                        <div>
                            <label
                                htmlFor="reg-password-confirm"
                                className="mb-1.5 block text-sm font-medium text-[#F4F4F5]"
                            >
                                Konfirmasi kata sandi
                            </label>
                            <input
                                id="reg-password-confirm"
                                type="password"
                                autoComplete="new-password"
                                required
                                value={form.data.password_confirmation}
                                onChange={(e) => form.setData('password_confirmation', e.target.value)}
                                className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            />
                        </div>

                        <button
                            type="submit"
                            disabled={form.processing}
                            className="mt-1 min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98] disabled:opacity-50"
                        >
                            {form.processing ? 'Mendaftarkan...' : 'Daftar'}
                        </button>
                    </form>

                    <p className="mt-6 text-center text-sm text-[#A1A1AA]">
                        Sudah punya akun?{' '}
                        <Link
                            href={intended ? `/login?intended=${encodeURIComponent(intended)}` : '/login'}
                            className="font-medium text-[#F4F4F5] underline underline-offset-4"
                        >
                            Masuk
                        </Link>
                    </p>
                </main>
            </div>
        </>
    );
}
