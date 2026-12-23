import { Head, Link } from '@inertiajs/react';
import { ArrowRight } from 'lucide-react';

const SPECS = [
    {
        index: '01',
        title: 'Otomatis & Idempoten',
        detail: 'Email mutasi masuk diverifikasi SPF, DKIM, dan HMAC-SHA256 sebelum dicatat tanpa duplikasi.',
    },
    {
        index: '02',
        title: 'Kolaborasi Terkontrol',
        detail: 'Undang pasangan atau tim melalui tautan sekali pakai bertoken SHA-256 yang kedaluwarsa dalam 48 jam.',
    },
    {
        index: '03',
        title: 'Presisi Integer Rupiah',
        detail: 'Seluruh nominal dan saldo berjalan dihitung sebagai integer 64-bit tanpa floating point.',
    },
];

export default function Welcome() {
    return (
        <>
            <Head title="Bonds — Tabungan Bersama Otomatis" />
            <div className="flex min-h-dvh flex-col bg-[#0B0B0D] text-[#F4F4F5]">
                <header className="mx-auto flex w-full max-w-5xl items-center justify-between px-5 py-5 md:px-8">
                    <div className="flex items-center gap-3">
                        <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-white/[0.12] bg-[#141417]">
                            <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" aria-hidden="true">
                                <circle cx="9.5" cy="12" r="4.5" stroke="#F4F4F5" strokeWidth="1.75" />
                                <circle
                                    cx="14.5"
                                    cy="12"
                                    r="4.5"
                                    stroke="#F4F4F5"
                                    strokeOpacity="0.65"
                                    strokeWidth="1.75"
                                />
                            </svg>
                        </span>
                        <span className="text-base font-semibold tracking-tight">Bonds</span>
                    </div>
                    <div className="flex items-center gap-2">
                        <Link
                            href="/login"
                            className="flex min-h-[44px] items-center rounded-xl border border-white/[0.08] px-4 text-sm font-medium text-[#F4F4F5] transition-colors duration-150 hover:bg-[#141417]"
                        >
                            Masuk
                        </Link>
                        <Link
                            href="/register"
                            className="hidden min-h-[44px] items-center rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-colors duration-150 hover:bg-white sm:flex"
                        >
                            Daftar
                        </Link>
                    </div>
                </header>

                <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col justify-center px-5 py-12 md:px-8">
                    <div className="max-w-2xl">
                        <p className="text-xs font-medium uppercase tracking-[0.16em] text-[#A1A1AA]">
                            Buku Besar Bersama · Superbank
                        </p>
                        <h1 className="mt-4 text-balance text-4xl font-semibold tracking-tight text-[#F4F4F5] md:text-5xl">
                            Tabungan bersama yang tercatat otomatis dari email mutasi.
                        </h1>
                        <p className="mt-5 max-w-[60ch] text-base leading-relaxed text-[#A1A1AA]">
                            Bonds membaca notifikasi transaksi Superbank yang diteruskan secara terverifikasi,
                            menghitung saldo berjalan dalam Rupiah utuh tanpa pembulatan, dan menjaga seluruh
                            kolaborator tetap selaras dalam satu buku besar.
                        </p>
                        <div className="mt-8 flex flex-wrap gap-3">
                            <Link
                                href="/register"
                                className="flex min-h-[44px] items-center gap-2 rounded-xl bg-[#F4F4F5] px-5 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98]"
                            >
                                <span>Mulai Buat Dompet</span>
                                <ArrowRight className="h-4 w-4" strokeWidth={1.75} />
                            </Link>
                            <Link
                                href="/login"
                                className="flex min-h-[44px] items-center rounded-xl border border-white/[0.1] bg-[#141417] px-5 text-sm font-medium text-[#F4F4F5] transition-colors duration-150 hover:bg-[#1C1C21]"
                            >
                                Sudah punya akun
                            </Link>
                        </div>
                    </div>

                    <section className="mt-16 grid gap-8 border-t border-white/[0.08] pt-8 md:grid-cols-12 md:gap-10">
                        <div className="md:col-span-4">
                            <p className="text-xs font-medium uppercase tracking-[0.16em] text-[#A1A1AA]">
                                Arsitektur Inti
                            </p>
                            <p className="mt-2 max-w-[34ch] text-sm leading-relaxed text-[#A1A1AA]">
                                Dirancang ringkas untuk satu sumber kebenaran saldo bersama tanpa pencatatan ulang.
                            </p>
                        </div>

                        <ol className="divide-y divide-white/[0.08] md:col-span-8">
                            {SPECS.map((item) => (
                                <li
                                    key={item.index}
                                    className="grid gap-2 py-4 first:pt-0 last:pb-0 sm:grid-cols-[44px_1fr] sm:items-baseline sm:gap-4"
                                >
                                    <span className="tabular-nums text-xs font-medium text-[#A1A1AA]">
                                        {item.index}
                                    </span>
                                    <div>
                                        <h2 className="text-sm font-semibold text-[#F4F4F5]">{item.title}</h2>
                                        <p className="mt-1 max-w-[56ch] text-sm leading-relaxed text-[#A1A1AA]">
                                            {item.detail}
                                        </p>
                                    </div>
                                </li>
                            ))}
                        </ol>
                    </section>
                </main>
            </div>
        </>
    );
}
