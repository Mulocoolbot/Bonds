import { X } from 'lucide-react';
import { type ReactNode, useEffect, useId } from 'react';

interface AdaptiveSheetProps {
    open: boolean;
    onClose: () => void;
    title: string;
    subtitle?: string;
    children: ReactNode;
}

export function AdaptiveSheet({ open, onClose, title, subtitle, children }: AdaptiveSheetProps) {
    const titleId = useId();

    useEffect(() => {
        if (!open) {
            return;
        }
        const handleKey = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                onClose();
            }
        };
        document.body.style.overflow = 'hidden';
        window.addEventListener('keydown', handleKey);
        return () => {
            document.body.style.overflow = '';
            window.removeEventListener('keydown', handleKey);
        };
    }, [open, onClose]);

    if (!open) {
        return null;
    }

    return (
        <div
            className="fixed inset-0 z-50 flex items-end justify-center md:items-stretch md:justify-end"
            role="dialog"
            aria-modal="true"
            aria-labelledby={titleId}
        >
            <button
                type="button"
                aria-label="Tutup panel"
                onClick={onClose}
                className="fixed inset-0 bg-black/70 transition-opacity duration-150"
            />
            <div className="sheet-enter relative z-10 flex max-h-[90dvh] w-full flex-col rounded-t-2xl border-t border-white/[0.08] bg-[#141417] md:h-dvh md:max-h-dvh md:max-w-md md:rounded-none md:border-t-0 md:border-l">
                <div className="flex justify-center pt-3 md:hidden" aria-hidden="true">
                    <span className="h-1 w-10 rounded-full bg-white/20" />
                </div>
                <header className="flex items-start justify-between gap-4 border-b border-white/[0.08] px-5 py-4 md:px-6 md:py-5">
                    <div className="min-w-0">
                        <h2 id={titleId} className="text-base font-semibold tracking-tight text-[#F4F4F5]">
                            {title}
                        </h2>
                        {subtitle && <p className="mt-0.5 text-sm text-[#A1A1AA]">{subtitle}</p>}
                    </div>
                    <button
                        type="button"
                        onClick={onClose}
                        aria-label="Tutup"
                        className="flex min-h-[44px] min-w-[44px] shrink-0 items-center justify-center rounded-xl border border-white/[0.08] text-[#A1A1AA] transition-colors duration-150 hover:bg-[#1C1C21] hover:text-[#F4F4F5] active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40"
                    >
                        <X className="h-4 w-4" strokeWidth={1.75} />
                    </button>
                </header>
                <div className="pb-safe flex-1 overflow-y-auto px-5 py-5 md:px-6">{children}</div>
            </div>
        </div>
    );
}
