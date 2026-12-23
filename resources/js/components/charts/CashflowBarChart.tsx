import { formatRupiah, formatShortDate } from '@/lib/format';
import type { CashflowSummary, DailyBalancePoint } from '@/types/bonds';

interface CashflowBarChartProps {
    series: DailyBalancePoint[];
    cashflow: CashflowSummary;
    masked: boolean;
}

export function CashflowBarChart({ series, cashflow, masked }: CashflowBarChartProps) {
    const visible = series.slice(-14);
    const maxVal = Math.max(1, ...visible.flatMap((point) => [point.income, point.expense]));

    return (
        <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
            <header className="mb-4 flex flex-wrap items-start justify-between gap-3">
                <div>
                    <p className="text-xs font-medium uppercase tracking-wider text-[#A1A1AA]">Arus Kas Periode</p>
                    <div className="mt-1.5 flex flex-wrap items-center gap-4 text-sm">
                        <span className="flex items-center gap-1.5">
                            <span className="h-2 w-2 rounded-full bg-[#6F9E83]" aria-hidden="true" />
                            <span className="tabular-nums font-medium text-[#6F9E83]">
                                {formatRupiah(cashflow.total_income, { signed: true, masked })}
                            </span>
                        </span>
                        <span className="flex items-center gap-1.5">
                            <span className="h-2 w-2 rounded-full bg-[#C2786B]" aria-hidden="true" />
                            <span className="tabular-nums font-medium text-[#C2786B]">
                                {formatRupiah(-cashflow.total_expense, { masked })}
                            </span>
                        </span>
                    </div>
                </div>
            </header>

            {visible.length === 0 ? (
                <div className="flex h-24 items-center">
                    <p className="text-sm text-[#A1A1AA]">Belum ada pergerakan masuk atau keluar.</p>
                </div>
            ) : (
                <div
                    className="flex h-28 items-end gap-2 border-b border-white/[0.08] pb-2"
                    role="img"
                    aria-label="Grafik batang arus kas masuk dan keluar"
                >
                    {visible.map((point) => {
                        const incomePct = Math.max(point.income > 0 ? 6 : 0, Math.round((point.income / maxVal) * 100));
                        const expensePct = Math.max(
                            point.expense > 0 ? 6 : 0,
                            Math.round((point.expense / maxVal) * 100),
                        );
                        return (
                            <div
                                key={point.date}
                                className="group flex h-full flex-1 flex-col items-center justify-end gap-1"
                                title={`${formatShortDate(point.date)}: +${formatRupiah(point.income, { masked })} / -${formatRupiah(point.expense, { masked })}`}
                            >
                                <div className="flex h-full w-full items-end justify-center gap-0.5">
                                    <span
                                        className="w-1.5 rounded-t-sm bg-[#6F9E83] transition-opacity duration-150 group-hover:opacity-100 md:w-2"
                                        style={{ height: `${incomePct}%` }}
                                    />
                                    <span
                                        className="w-1.5 rounded-t-sm bg-[#C2786B] transition-opacity duration-150 group-hover:opacity-100 md:w-2"
                                        style={{ height: `${expensePct}%` }}
                                    />
                                </div>
                            </div>
                        );
                    })}
                </div>
            )}

            {visible.length > 0 && (
                <div className="mt-2 flex items-center justify-between text-[11px] text-[#A1A1AA]">
                    <span>{formatShortDate(visible[0].date)}</span>
                    <span>{formatShortDate(visible[visible.length - 1].date)}</span>
                </div>
            )}
        </section>
    );
}
