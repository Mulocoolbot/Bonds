import { router } from '@inertiajs/react';
import { Upload } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { AdaptiveSheet } from '@/components/AdaptiveSheet';
import { formatRupiah, formatShortDate } from '@/lib/format';
import type { ImportOutcome } from '@/types/bonds';

interface ImportStatementSheetProps {
    open: boolean;
    onClose: () => void;
    walletId: string;
}

function readCsrfHeaders(): Record<string, string> {
    const metaToken = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content;
    if (metaToken) {
        return { 'X-CSRF-TOKEN': metaToken };
    }
    const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
    return match ? { 'X-XSRF-TOKEN': decodeURIComponent(match[1]) } : {};
}

export function ImportStatementSheet({ open, onClose, walletId }: ImportStatementSheetProps) {
    const [file, setFile] = useState<File | null>(null);
    const [preview, setPreview] = useState<ImportOutcome | null>(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const newRowCount = preview ? preview.rows.length - preview.duplicate_count : 0;

    const resetAndClose = () => {
        setFile(null);
        setPreview(null);
        setError(null);
        setBusy(false);
        onClose();
    };

    const sendImport = async (mode: 'preview' | 'commit') => {
        if (!file) {
            setError('Pilih file CSV atau PDF terlebih dahulu.');
            return;
        }
        setBusy(true);
        setError(null);
        try {
            const body = new FormData();
            body.append('file', file);
            body.append('mode', mode);
            const response = await fetch(`/wallets/${walletId}/transactions/import`, {
                method: 'POST',
                headers: {
                    Accept: 'application/json',
                    ...readCsrfHeaders(),
                },
                body,
                credentials: 'same-origin',
            });
            if (!response.ok) {
                const payload = (await response.json().catch(() => ({}))) as { message?: string };
                throw new Error(payload.message ?? 'Gagal memproses file mutasi.');
            }
            const outcome = (await response.json()) as ImportOutcome;
            if (mode === 'preview') {
                setPreview(outcome);
            } else {
                router.reload();
                resetAndClose();
            }
        } catch (err) {
            setError(err instanceof Error ? err.message : 'Gagal memproses file mutasi.');
        } finally {
            setBusy(false);
        }
    };

    const handleSubmit = (event: FormEvent) => {
        event.preventDefault();
        void sendImport(preview ? 'commit' : 'preview');
    };

    const submitLabel = busy ? 'Memproses...' : preview ? 'Impor Baris Baru' : 'Pratinjau File';

    return (
        <AdaptiveSheet
            open={open}
            onClose={resetAndClose}
            title="Impor Mutasi (CSV / PDF)"
            subtitle="Baris yang sudah pernah tercatat akan dilewati otomatis."
        >
            <form onSubmit={handleSubmit} className="flex flex-col gap-4">
                <label className="flex min-h-[112px] cursor-pointer flex-col items-center justify-center gap-2 rounded-2xl border border-dashed border-white/[0.16] bg-[#0B0B0D] px-4 py-6 text-center transition-colors duration-150 hover:border-white/30 focus-within:ring-2 focus-within:ring-[#F4F4F5]/30">
                    <Upload className="h-5 w-5 text-[#A1A1AA]" strokeWidth={1.75} />
                    <span className="text-sm font-medium text-[#F4F4F5]">
                        {file ? file.name : 'Pilih file CSV atau PDF mutasi'}
                    </span>
                    <span className="text-xs text-[#A1A1AA]">Maksimal 5 MB</span>
                    <input
                        type="file"
                        accept=".csv,.pdf,text/csv,application/pdf"
                        className="sr-only"
                        onChange={(e) => {
                            setFile(e.target.files?.[0] ?? null);
                            setPreview(null);
                            setError(null);
                        }}
                    />
                </label>

                {error && (
                    <div
                        role="alert"
                        className="rounded-xl border border-[#C2786B]/30 bg-[#C2786B]/10 px-3.5 py-2.5 text-xs leading-relaxed text-[#E3A79C]"
                    >
                        {error}
                    </div>
                )}

                {preview && (
                    <div className="rounded-xl border border-white/[0.08] bg-[#0B0B0D] p-3.5">
                        <div className="mb-2 flex flex-wrap items-center justify-between gap-2 text-xs text-[#A1A1AA]">
                            <span>
                                {preview.matched_section ? `${preview.matched_section} · ` : ''}
                                {preview.rows.length} baris terdeteksi
                            </span>
                            <span className="tabular-nums">{preview.duplicate_count} duplikat</span>
                        </div>

                        {preview.skipped_sub_rupiah > 0 && (
                            <p className="mb-2.5 rounded-lg border border-white/[0.08] bg-[#141417] px-2.5 py-1.5 text-[11px] leading-relaxed text-[#A1A1AA]">
                                {preview.skipped_sub_rupiah} baris di bawah Rp1 dilewati otomatis.
                            </p>
                        )}

                        {newRowCount === 0 ? (
                            <p className="py-3 text-center text-xs text-[#A1A1AA]">
                                Tidak ada baris baru untuk diimpor dari file ini.
                            </p>
                        ) : (
                            <ul className="max-h-48 divide-y divide-white/[0.06] overflow-y-auto">
                                {preview.rows.slice(0, 12).map((row) => {
                                    const signed = row.type === 'income' ? row.amount : -row.amount;
                                    const amountTone = row.duplicate
                                        ? 'text-[#A1A1AA]'
                                        : row.type === 'income'
                                          ? 'text-[#6F9E83]'
                                          : 'text-[#C2786B]';
                                    return (
                                        <li
                                            key={row.external_ref}
                                            className="flex items-center justify-between gap-3 py-2 text-xs"
                                        >
                                            <div className="min-w-0">
                                                <p className="truncate text-[#F4F4F5]">{row.description}</p>
                                                <p className="text-[#A1A1AA]">
                                                    {formatShortDate(row.transacted_at)}
                                                    {row.duplicate ? ' · duplikat' : ''}
                                                </p>
                                            </div>
                                            <span className={`tabular-nums shrink-0 font-medium ${amountTone}`}>
                                                {formatRupiah(signed, { signed: true })}
                                            </span>
                                        </li>
                                    );
                                })}
                            </ul>
                        )}
                    </div>
                )}

                <button
                    type="submit"
                    disabled={busy || !file || (preview !== null && newRowCount === 0)}
                    className="mt-1 min-h-[44px] w-full rounded-xl bg-[#F4F4F5] px-4 text-sm font-semibold text-[#0B0B0D] transition-all duration-150 hover:bg-white active:scale-[0.98] disabled:opacity-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#F4F4F5]/40"
                >
                    {submitLabel}
                </button>
            </form>
        </AdaptiveSheet>
    );
}
