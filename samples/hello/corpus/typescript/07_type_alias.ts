// Discriminated union plus mapped and conditional aliases.
export type Result<T> =
  | { kind: "ok"; value: T }
  | { kind: "err"; message: string };

export type Nullable<T> = T | null;

export type ReadonlyRecord<K extends string, V> = { readonly [P in K]: V };

export function unwrapOr<T>(result: Result<T>, fallback: T): T {
  if (result.kind === "ok") {
    return result.value;
  }
  return fallback;
}
