import { Link } from '@inertiajs/react';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-dvh items-center justify-center bg-[#0B0B0D] px-6 text-[#F4F4F5]">
            <main className="flex flex-col items-center gap-4 text-center">
                <div className="flex items-center gap-4">
                    <span className="tabular-nums border-r border-white/[0.12] pr-4 text-lg font-semibold text-[#F4F4F5]">
                        {error.status}
                    </span>
                    <p className="text-sm text-[#A1A1AA]">{error.message}</p>
                </div>
                <Link
                    href="/"
                    className="mt-2 inline-flex min-h-[44px] items-center rounded-xl border border-white/[0.08] bg-[#141417] px-4 text-sm font-medium text-[#F4F4F5] hover:bg-[#1C1C21]"
                >
                    Kembali ke Beranda
                </Link>
            </main>
        </div>
    );
}
