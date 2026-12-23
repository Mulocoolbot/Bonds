import { Head, Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

interface LoginProps {
    intended?: string | null;
}

export default function Login({ intended }: LoginProps) {
    const form = useForm({
        email: '',
        password: '',
        remember: false,
        intended: intended ?? '',
    });

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/login');
    };

    return (
        <>
            <Head title="Masuk — Bonds" />
            <div className="flex min-h-dvh items-center justify-center bg-[#0B0B0D] px-4 py-10 text-[#F4F4F5]">
                <main className="w-full max-w-sm rounded-2xl border border-white/[0.08] bg-[#141417] p-6 md:p-7">
                    <div className="mb-6">
                        <Link href="/" className="text-xs font-medium uppercase tracking-[0.14em] text-[#A1A1AA]">
                            Bonds
                        </Link>
                        <h1 className="mt-2 text-2xl font-semibold tracking-tight text-[#F4F4F5]">Masuk ke akun</h1>
                        <p className="mt-1 text-sm text-[#A1A1AA]">Akses dompet dan buku besar bersama Anda.</p>
                    </div>

                    <form onSubmit={handleSubmit} className="flex flex-col gap-4">
                        <div>
                            <label htmlFor="login-email" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                                Email
                            </label>
                            <input
                                id="login-email"
                                type="email"
                                autoComplete="email"
                                required
                                value={form.data.email}
                                onChange={(e) => form.setData('email', e.target.value)}
                                className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] placeholder:text-[#A1A1AA]/60 focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            />
                            {form.errors.email && <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.email}</p>}
                        </div>

                        <div>
                            <label htmlFor="login-password" className="mb-1.5 block text-sm font-medium text-[#F4F4F5]">
                                Kata sandi
                            </label>
                            <input
                                id="login-password"
                                type="password"
                                autoComplete="current-password"
                                required
                                value={form.data.password}
                                onChange={(e) => form.setData('password', e.target.value)}
                                className="min-h-[44px] w-full rounded-xl border border-white/[0.08] bg-[#0B0B0D] px-3.5 text-sm text-[#F4F4F5] focus:border-white/25 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/30"
                            />
                            {form.errors.password && (
                                <p className="mt-1.5 text-xs text-[#C2786B]">{form.errors.password}</p>
                            )}
                        </div>

                        <label className="flex min-h-[44px] cursor-pointer items-center gap-2.5 text-sm text-[#A1A1AA]">
                            <input
                                type="checkbox"
                                checked={form.data.remember}
                                onChange={(e) => form.setData('remember', e.target.checked)}
                                className="h-4 w-4 rounded border-white/20 bg-[#0B0B0D]"
                            />
                            <span>Tetap masuk di perangkat ini</span>
                        </label>

                        <button
                            type="submit"
                            disabled={form.processing}
                            className="min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98] disabled:opacity-50"
                        >
                            {form.processing ? 'Memproses...' : 'Masuk'}
                        </button>
                    </form>

                    <p className="mt-6 text-center text-sm text-[#A1A1AA]">
                        Belum punya akun?{' '}
                        <Link
                            href={intended ? `/register?intended=${encodeURIComponent(intended)}` : '/register'}
                            className="font-medium text-[#F4F4F5] underline underline-offset-4"
                        >
                            Daftar sekarang
                        </Link>
                    </p>
                </main>
            </div>
        </>
    );
}
