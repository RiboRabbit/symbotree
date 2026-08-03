// Generic container with a constrained type parameter.
export interface Identified {
  id: string;
}

export class Repository<T extends Identified> {
  private readonly rows = new Map<string, T>();

  put(row: T): void {
    this.rows.set(row.id, row);
  }

  get(id: string): T | undefined {
    return this.rows.get(id);
  }
}

export function firstOf<T>(items: readonly T[]): T | undefined {
  return items.length > 0 ? items[0] : undefined;
}
