// CTXPACK-1901 packing-quality fixture: a module-scale TypeScript service.
//
// Deliberately shaped like a real service module rather than a snippet: the
// type contracts (interfaces, type aliases, enums) that a caller must honour
// sit beside enough executable structure for STREAM-302 percentile
// thresholding to have something to drop. Repeated `*Desk` classes give the
// CTXPACK-1803 edit-mode ambiguity contract structural twins to refuse on.

export enum SettlementState {
  Pending = "pending",
  Cleared = "cleared",
  Rejected = "rejected",
}

export enum Venue {
  Primary = "primary",
  Dark = "dark",
}

export interface LedgerEntry {
  readonly id: string;
  amountMinor: number;
  currency: string;
  state: SettlementState;
  settledAt?: Date;
}

export interface RiskLimits {
  readonly maxExposureMinor: number;
  readonly maxOrdersPerWindow: number;
}

export interface Desk<T extends LedgerEntry> {
  readonly venue: Venue;
  admit(entry: T): boolean;
  settle(entry: T): T;
}

export type Result<T> =
  | { kind: "ok"; value: T }
  | { kind: "err"; message: string };

export type EntryFilter = (entry: LedgerEntry) => boolean;

export type ExposureByCurrency = ReadonlyMap<string, number>;

const DEFAULT_LIMITS: RiskLimits = {
  maxExposureMinor: 1_000_000,
  maxOrdersPerWindow: 32,
};

export function riskCheck(entry: LedgerEntry, limits: RiskLimits): boolean {
  if (entry.amountMinor < 0) {
    return false;
  }
  if (entry.amountMinor > limits.maxExposureMinor) {
    return false;
  }
  return entry.currency.length === 3;
}

export function coreExposure(entries: readonly LedgerEntry[]): number {
  let total = 0;
  for (const entry of entries) {
    if (entry.state === SettlementState.Rejected) {
      continue;
    }
    total += entry.amountMinor;
    if (total > DEFAULT_LIMITS.maxExposureMinor) {
      total = DEFAULT_LIMITS.maxExposureMinor;
    }
  }
  return total;
}

export function exposureByCurrency(
  entries: readonly LedgerEntry[],
): ExposureByCurrency {
  const byCurrency = new Map<string, number>();
  for (const entry of entries) {
    const previous = byCurrency.get(entry.currency) ?? 0;
    byCurrency.set(entry.currency, previous + entry.amountMinor);
  }
  return byCurrency;
}

export abstract class BaseDesk<T extends LedgerEntry> implements Desk<T> {
  protected constructor(
    readonly venue: Venue,
    protected readonly limits: RiskLimits = DEFAULT_LIMITS,
  ) {}

  abstract label(): string;

  admit(entry: T): boolean {
    if (!riskCheck(entry, this.limits)) {
      return false;
    }
    return entry.state === SettlementState.Pending;
  }

  settle(entry: T): T {
    if (!this.admit(entry)) {
      return { ...entry, state: SettlementState.Rejected };
    }
    return { ...entry, state: SettlementState.Cleared, settledAt: new Date(0) };
  }

  describe(): string {
    return `${this.label()}@${this.venue}`;
  }
}

export class PrimaryDesk extends BaseDesk<LedgerEntry> {
  constructor(limits: RiskLimits = DEFAULT_LIMITS) {
    super(Venue.Primary, limits);
  }

  label(): string {
    return "primary-desk";
  }

  route(entry: LedgerEntry): Result<LedgerEntry> {
    if (!this.admit(entry)) {
      return { kind: "err", message: `rejected ${entry.id}` };
    }
    return { kind: "ok", value: this.settle(entry) };
  }
}

export class DarkDesk extends BaseDesk<LedgerEntry> {
  constructor(limits: RiskLimits = DEFAULT_LIMITS) {
    super(Venue.Dark, limits);
  }

  label(): string {
    return "dark-desk";
  }

  route(entry: LedgerEntry): Result<LedgerEntry> {
    if (!this.admit(entry)) {
      return { kind: "err", message: `rejected ${entry.id}` };
    }
    return { kind: "ok", value: this.settle(entry) };
  }
}

export class Repository<T extends LedgerEntry> {
  private readonly rows = new Map<string, T>();

  put(row: T): void {
    this.rows.set(row.id, row);
  }

  get(id: string): T | undefined {
    return this.rows.get(id);
  }

  filter(predicate: EntryFilter): T[] {
    const kept: T[] = [];
    for (const row of this.rows.values()) {
      if (predicate(row)) {
        kept.push(row);
      }
    }
    return kept;
  }
}

export async function settleAll(
  desk: Desk<LedgerEntry>,
  entries: readonly LedgerEntry[],
): Promise<Result<LedgerEntry>[]> {
  const out: Result<LedgerEntry>[] = [];
  for (const entry of entries) {
    // Simulated await boundary; fixtures never touch the network.
    await Promise.resolve();
    try {
      const settled = desk.settle(entry);
      if (settled.state === SettlementState.Rejected) {
        out.push({ kind: "err", message: `rejected ${entry.id}` });
      } else {
        out.push({ kind: "ok", value: settled });
      }
    } catch (error) {
      out.push({ kind: "err", message: String(error) });
    }
  }
  return out;
}

export function unwrapOr<T>(result: Result<T>, fallback: T): T {
  switch (result.kind) {
    case "ok":
      return result.value;
    default:
      return fallback;
  }
}

export function isLedgerEntry(value: unknown): value is LedgerEntry {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  return "amountMinor" in value && "currency" in value;
}
