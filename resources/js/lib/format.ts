import type { TransactionRecord } from '@/types/bonds';

const rupiahFormatter = new Intl.NumberFormat('id-ID', {
    maximumFractionDigits: 0,
});

export interface FormatRupiahOptions {
    signed?: boolean;
    masked?: boolean;
}

export function formatRupiah(amount: number, options: FormatRupiahOptions = {}): string {
    if (options.masked) {
        return 'Rp ••••••';
    }

    const safe = Number.isFinite(amount) ? Math.trunc(amount) : 0;
    const formatted = rupiahFormatter.format(Math.abs(safe));

    if (safe < 0) {
        return `-Rp ${formatted}`;
    }

    if (options.signed && safe > 0) {
        return `+Rp ${formatted}`;
    }

    return `Rp ${formatted}`;
}

export function parseRupiahInput(raw: string, allowNegative = false): number | null {
    const trimmed = raw.trim();
    if (!trimmed) {
        return null;
    }

    const negative = allowNegative && trimmed.startsWith('-');
    const digits = trimmed.replace(/\D/g, '');
    if (!digits) {
        return null;
    }

    const parsed = Number.parseInt(digits, 10);
    if (!Number.isSafeInteger(parsed)) {
        return null;
    }

    return negative ? -parsed : parsed;
}

export function formatShortDate(iso: string): string {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) {
        return iso;
    }
    return new Intl.DateTimeFormat('id-ID', {
        day: 'numeric',
        month: 'short',
        timeZone: 'Asia/Jakarta',
    }).format(date);
}

export function formatDateGroup(iso: string): string {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) {
        return iso;
    }
    return new Intl.DateTimeFormat('id-ID', {
        weekday: 'long',
        day: 'numeric',
        month: 'long',
        year: 'numeric',
        timeZone: 'Asia/Jakarta',
    }).format(date);
}

export function formatTimeWib(iso: string): string {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) {
        return '';
    }
    const formatted = new Intl.DateTimeFormat('id-ID', {
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
        timeZone: 'Asia/Jakarta',
    }).format(date);
    return `${formatted} WIB`;
}

export function formatDateTimeWib(iso: string): string {
    return `${formatShortDate(iso)}, ${formatTimeWib(iso)}`;
}

export function initialsFromName(name: string): string {
    const parts = name.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) {
        return '?';
    }
    if (parts.length === 1) {
        return parts[0].slice(0, 2).toUpperCase();
    }
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

export function sourceLabel(tx: TransactionRecord): string {
    if (tx.type === 'adjustment') {
        return 'Penyesuaian';
    }
    if (tx.source === 'webhook') {
        return 'Auto Superbank';
    }
    if (tx.external_ref?.startsWith('import:')) {
        return 'Impor';
    }
    return tx.source === 'email' ? 'Auto Superbank' : 'Manual';
}

export function emailStatusMeta(status: string): { label: string; className: string } {
    switch (status) {
        case 'parsed':
            return { label: 'Tersinkron', className: 'text-[#6F9E83] border-[#6F9E83]/30 bg-[#6F9E83]/10' };
        case 'duplicate':
            return { label: 'Duplikat', className: 'text-[#A1A1AA] border-white/10 bg-white/5' };
        case 'ignored_non_transaction':
            return { label: 'Non-transaksi', className: 'text-[#A1A1AA] border-white/10 bg-white/5' };
        case 'rejected_auth':
            return { label: 'Auth ditolak', className: 'text-[#C2786B] border-[#C2786B]/30 bg-[#C2786B]/10' };
        case 'unmatched_wallet':
            return { label: 'Belum cocok', className: 'text-[#C2786B] border-[#C2786B]/30 bg-[#C2786B]/10' };
        default:
            return { label: status, className: 'text-[#A1A1AA] border-white/10 bg-white/5' };
    }
}
