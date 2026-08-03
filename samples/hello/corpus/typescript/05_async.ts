// Async boundary with a typed promise result.
export interface Quote {
  symbol: string;
  priceMinor: number;
}

export async function fetchQuote(symbol: string): Promise<Quote> {
  // Simulated await point; no network in fixtures.
  await Promise.resolve();
  return { symbol: symbol.toUpperCase(), priceMinor: 0 };
}

export async function fetchAll(symbols: readonly string[]): Promise<Quote[]> {
  const pending = symbols.map((symbol) => fetchQuote(symbol));
  return Promise.all(pending);
}
