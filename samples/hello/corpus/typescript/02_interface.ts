// The declared shape every consumer of a ledger entry must honour.
export interface LedgerEntry {
  readonly id: string;
  amountMinor: number;
  currency: string;
  settledAt?: Date;
  describe(): string;
}

export interface AuditedEntry extends LedgerEntry {
  auditedBy: string;
}

export function describeEntry(entry: LedgerEntry): string {
  return `${entry.id}: ${entry.amountMinor} ${entry.currency}`;
}
