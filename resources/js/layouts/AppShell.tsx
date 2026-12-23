import { Link, router, usePage } from '@inertiajs/react';
import { ArrowLeftRight, Home, LogOut, Wallet } from 'lucide-react';
import type { ReactNode } from 'react';
import type { SharedProps } from '@/types/bonds';

export type NavTab = 'home' | 'transactions' | 'wallets';

interface AppShellProps {
    active: NavTab;
    children: ReactNode;
}

const NAV_ITEMS: Array<{ key: NavTab; label: string; href: string; icon: typeof Home }> = [
    { key: 'home', label: 'Beranda', href: '/', icon: Home },
    { key: 'transactions', label: 'Mutasi', href: '/transactions', icon: ArrowLeftRight },
    { key: 'wallets', label: 'Dompet', href: '/wallets', icon: Wallet },
];

export function AppShell({ active, children }: AppShellProps) {
    const page = usePage();
    const shared = page.props as unknown as SharedProps;
    const user = shared.auth?.user ?? null;

    const handleLogout = () => {
        router.post('/logout');
    };

    return (
        <div className="flex min-h-dvh w-full overflow-x-hidden bg-[#0B0B0D] text-[#F4F4F5]">
            <aside className="hidden md:fixed md:inset-y-0 md:left-0 md:flex md:w-60 md:flex-col md:border-r md:border-white/[0.08] md:bg-[#0B0B0D]">
                <div className="flex h-16 items-center gap-3 px-6">
                    <span className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/[0.12] bg-[#141417]">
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
                    <span className="text-base font-semibold tracking-tight text-[#F4F4F5]">Bonds</span>
                </div>

                <nav className="flex flex-1 flex-col gap-1 px-3 py-4" aria-label="Navigasi utama">
                    {NAV_ITEMS.map(({ key, label, href, icon: Icon }) => {
                        const isActive = active === key;
                        return (
                            <Link
                                key={key}
                                href={href}
                                className={`flex min-h-[44px] items-center gap-3 rounded-xl px-3.5 text-sm font-medium transition-all duration-150 active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40 ${
                                    isActive
                                        ? 'border border-white/[0.08] bg-[#141417] text-[#F4F4F5]'
                                        : 'border border-transparent text-[#A1A1AA] hover:bg-[#141417]/60 hover:text-[#F4F4F5]'
                                }`}
                            >
                                <Icon className="h-4 w-4 shrink-0" strokeWidth={1.75} />
                                <span>{label}</span>
                            </Link>
                        );
                    })}
                </nav>

                {user && (
                    <div className="border-t border-white/[0.08] p-3">
                        <div className="px-3 py-2">
                            <p className="truncate text-sm font-medium text-[#F4F4F5]">{user.name}</p>
                            <p className="truncate text-xs text-[#A1A1AA]">{user.email}</p>
                        </div>
                        <button
                            type="button"
                            onClick={handleLogout}
                            className="mt-1 flex min-h-[44px] w-full items-center gap-3 rounded-xl px-3 text-sm font-medium text-[#A1A1AA] transition-all duration-150 hover:bg-[#141417] hover:text-[#F4F4F5] active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40"
                        >
                            <LogOut className="h-4 w-4 shrink-0" strokeWidth={1.75} />
                            <span>Keluar</span>
                        </button>
                    </div>
                )}
            </aside>

            <main className="flex-1 pb-24 md:ml-60 md:pb-12">
                <div className="mx-auto w-full max-w-5xl px-4 py-5 md:px-8 md:py-8">{children}</div>
            </main>

            <nav
                className="fixed inset-x-0 bottom-0 z-40 border-t border-white/[0.08] bg-[#0B0B0D]/95 backdrop-blur-sm md:hidden"
                aria-label="Navigasi bawah"
                style={{ paddingBottom: 'env(safe-area-inset-bottom)' }}
            >
                <div className="grid grid-cols-3 px-2 py-1">
                    {NAV_ITEMS.map(({ key, label, href, icon: Icon }) => {
                        const isActive = active === key;
                        return (
                            <Link
                                key={key}
                                href={href}
                                className={`flex min-h-[48px] min-w-[44px] flex-col items-center justify-center gap-1 rounded-xl text-[11px] font-medium transition-colors duration-150 active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40 ${
                                    isActive ? 'text-[#F4F4F5]' : 'text-[#A1A1AA]'
                                }`}
                            >
                                <Icon className="h-5 w-5" strokeWidth={1.75} />
                                <span>{label}</span>
                            </Link>
                        );
                    })}
                </div>
            </nav>
        </div>
    );
}
