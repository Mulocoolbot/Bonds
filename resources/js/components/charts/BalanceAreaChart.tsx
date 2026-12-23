import { useId, useState } from 'react';
import { formatRupiah, formatShortDate } from '@/lib/format';
import type { DailyBalancePoint } from '@/types/bonds';

interface BalanceAreaChartProps {
    series: DailyBalancePoint[];
    currentBalance: number;
    masked: boolean;
}

export function BalanceAreaChart({ series, currentBalance, masked }: BalanceAreaChartProps) {
    const gradientId = useId();
    const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);

    if (series.length === 0) {
        return (
            <div className="flex h-44 flex-col justify-between rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
                <span className="text-xs font-medium uppercase tracking-wider text-[#A1A1AA]">Tren Saldo Berjalan</span>
                <div className="flex flex-1 items-center">
                    <p className="text-sm text-[#A1A1AA]">Grafik akan muncul setelah transaksi pertama tercatat.</p>
                </div>
            </div>
        );
    }

    const points = series.length === 1 ? [series[0], series[0]] : series;
    const values = points.map((p) => p.ending_balance);
    const minVal = Math.min(...values);
    const maxVal = Math.max(...values);
    const spread = Math.max(maxVal - minVal, 1);
    const width = 480;
    const height = 140;
    const padY = 16;

    const coords = points.map((point, index) => {
        const x = (index / (points.length - 1)) * width;
        const y = height - padY - ((point.ending_balance - minVal) / spread) * (height - padY * 2);
        return { x, y, point };
    });

    const linePath = coords.map((c, idx) => `${idx === 0 ? 'M' : 'L'} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`).join(' ');
    const areaPath = `${linePath} L ${width} ${height} L 0 ${height} Z`;

    const active = hoveredIndex !== null ? coords[Math.min(hoveredIndex, coords.length - 1)] : null;
    const displayValue = active ? active.point.ending_balance : currentBalance;
    const displayLabel = active ? formatShortDate(active.point.date) : 'Saldo akhir periode';

    return (
        <section className="rounded-2xl border border-white/[0.08] bg-[#141417] p-5">
            <header className="mb-3 flex items-baseline justify-between gap-3">
                <div>
                    <p className="text-xs font-medium uppercase tracking-wider text-[#A1A1AA]">Saldo Berjalan</p>
                    <p className="tabular-nums mt-1 text-lg font-semibold tracking-tight text-[#F4F4F5]">
                        {formatRupiah(displayValue, { masked })}
                    </p>
                </div>
                <span className="text-xs text-[#A1A1AA]">{displayLabel}</span>
            </header>

            <svg
                viewBox={`0 0 ${width} ${height}`}
                className="h-32 w-full overflow-visible"
                role="img"
                aria-label="Grafik area saldo berjalan"
                onMouseLeave={() => setHoveredIndex(null)}
            >
                <defs>
                    <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="#F4F4F5" stopOpacity="0.14" />
                        <stop offset="100%" stopColor="#F4F4F5" stopOpacity="0" />
                    </linearGradient>
                </defs>
                <line
                    x1="0"
                    y1={height - 1}
                    x2={width}
                    y2={height - 1}
                    stroke="rgba(255,255,255,0.08)"
                    strokeWidth="1"
                />
                <path d={areaPath} fill={`url(#${gradientId})`} />
                <path d={linePath} fill="none" stroke="#F4F4F5" strokeWidth="1.75" strokeLinejoin="round" />

                {active && (
                    <>
                        <line
                            x1={active.x}
                            y1={0}
                            x2={active.x}
                            y2={height}
                            stroke="rgba(255,255,255,0.16)"
                            strokeWidth="1"
                            strokeDasharray="3 3"
                        />
                        <circle cx={active.x} cy={active.y} r="4" fill="#F4F4F5" stroke="#0B0B0D" strokeWidth="2" />
                    </>
                )}

                {coords.map((c, idx) => (
                    <rect
                        key={`${c.point.date}-${idx}`}
                        x={Math.max(0, c.x - width / coords.length / 2)}
                        y={0}
                        width={width / coords.length}
                        height={height}
                        fill="transparent"
                        onMouseEnter={() => setHoveredIndex(idx)}
                    />
                ))}
            </svg>

            <div className="mt-2 flex items-center justify-between text-[11px] text-[#A1A1AA]">
                <span>{formatShortDate(series[0].date)}</span>
                <span>{formatShortDate(series[series.length - 1].date)}</span>
            </div>
        </section>
    );
}
