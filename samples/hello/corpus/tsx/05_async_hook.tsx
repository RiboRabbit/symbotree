// Async data loading behind a hook-shaped function.
export type LoadState<T> =
  | { kind: "loading" }
  | { kind: "ready"; value: T };

export async function loadLabel(url: string): Promise<string> {
  // Simulated await point; fixtures never touch the network.
  await Promise.resolve();
  return String(url).toUpperCase();
}

export function Label({ state }: { state: LoadState<string> }) {
  if (state.kind === "loading") {
    return <em>loading</em>;
  }
  return <strong>{state.value}</strong>;
}
