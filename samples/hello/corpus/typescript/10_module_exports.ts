// Module surface: typed constants, re-export shape and a type guard.
import type { LedgerEntry } from "./02_interface";

export const CURRENCY_DEFAULT = "USD" as const;

export const LIMITS: ReadonlyMap<string, number> = new Map([
  ["USD", 1_000_000],
  ["EUR", 900_000],
]);

export type EntryFilter = (entry: LedgerEntry) => boolean;

export function isLedgerEntry(value: unknown): value is LedgerEntry {
  return typeof value === "object" && value !== null && "amountMinor" in value;
}
