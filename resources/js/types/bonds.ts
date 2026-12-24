export type WalletRole = 'owner' | 'contributor';
export type TransactionType = 'income' | 'expense' | 'adjustment';
export type TransactionSource = 'manual' | 'email' | 'webhook';
export type LedgerRange = '7H' | '1B' | '1T' | 'MAX';
export type TransactionFilterType = 'all' | 'income' | 'expense' | 'adjustment';

export interface User {
    id: string;
    name: string;
    email: string;
}

export interface SharedProps {
    name: string;
    status: string | null;
    auth: {
        user: User | null;
    };
}

export interface WalletSummary {
    id: string;
    name: string;
    owner_id: string;
    initial_balance: number;
    account_identifier: string | null;
    role: WalletRole;
    current_balance: number;
    total_income: number;
    total_expense: number;
    total_adjustment: number;
    created_at: string;
    updated_at: string;
}

export interface TransactionRecord {
    id: string;
    wallet_id: string;
    recorded_by: string | null;
    type: TransactionType;
    amount: number;
    description: string;
    source: TransactionSource;
    external_ref: string | null;
    transacted_at: string;
    created_at: string;
}

export interface WalletLedgerSummary {
    initial_balance: number;
    total_income: number;
    total_expense: number;
    total_adjustment: number;
    current_balance: number;
}

export interface CashflowSummary {
    total_income: number;
    total_expense: number;
    net_cashflow: number;
}

export interface DailyBalancePoint {
    date: string;
    income: number;
    expense: number;
    adjustment: number;
    net_change: number;
    ending_balance: number;
}

export interface LedgerQueryResult {
    range: LedgerRange;
    filter_type: TransactionFilterType;
    summary: WalletLedgerSummary;
    cashflow: CashflowSummary;
    daily_series: DailyBalancePoint[];
    transactions: TransactionRecord[];
}

export interface WalletMemberSummary {
    user_id: string;
    name: string;
    email: string;
    role: WalletRole;
    joined_at: string;
}

export interface PendingInvitationSummary {
    id: string;
    wallet_id: string;
    email: string;
    invited_by: string;
    inviter_name: string;
    expires_at: string;
    created_at: string;
}

export interface WalletMembersPayload {
    members: WalletMemberSummary[];
    pending_invitations: PendingInvitationSummary[];
}

export interface EmailLogSummary {
    id: string;
    sender: string;
    subject: string;
    parse_status: string;
    parse_error: string | null;
    received_at: string;
}

export type InvitationAccountState =
    | 'invalid'
    | 'register_required'
    | 'login_required'
    | 'ready_to_accept'
    | 'email_mismatch';

export interface InvitationConfirmation {
    valid: boolean;
    account_state: InvitationAccountState;
    wallet_name: string | null;
    inviter_name: string | null;
    email: string | null;
    expires_at: string | null;
    current_user_email: string | null;
    email_matches: boolean;
    can_accept: boolean;
    login_url: string | null;
    message: string | null;
}

export interface ImportRowPreview {
    transacted_at: string;
    type: TransactionType;
    amount: number;
    description: string;
    external_ref: string;
    duplicate: boolean;
}

export interface ImportOutcome {
    mode: 'preview' | 'commit';
    imported_count: number;
    duplicate_count: number;
    skipped_count: number;
    skipped_sub_rupiah: number;
    matched_section: string | null;
    rows: ImportRowPreview[];
}
