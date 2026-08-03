// Settlement lifecycle, as a string enum plus a const enum of retry budgets.
export enum SettlementState {
  Pending = "pending",
  Cleared = "cleared",
  Rejected = "rejected",
}

export const enum RetryBudget {
  None = 0,
  Standard = 3,
}

export function isTerminal(state: SettlementState): boolean {
  switch (state) {
    case SettlementState.Cleared:
    case SettlementState.Rejected:
      return true;
    default:
      return false;
  }
}
