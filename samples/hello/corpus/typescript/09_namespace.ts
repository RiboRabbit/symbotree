// Namespace + ambient declaration: the `.d.ts`-shaped surface of a module.
declare global {
  interface Window {
    __symbotreeReady?: boolean;
  }
}

export namespace Money {
  export interface Amount {
    minor: number;
    currency: string;
  }

  export function zero(currency: string): Amount {
    return { minor: 0, currency };
  }
}

export function isZero(amount: Money.Amount): boolean {
  return amount.minor === 0;
}
