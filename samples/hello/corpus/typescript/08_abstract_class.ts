// Abstract base with an abstract method signature and a concrete subclass.
export abstract class Router {
  protected constructor(protected readonly venue: string) {}

  abstract route(orderId: string): string;

  describe(): string {
    return `router(${this.venue})`;
  }
}

export class DirectRouter extends Router {
  constructor() {
    super("direct");
  }

  route(orderId: string): string {
    return `${this.venue}:${orderId}`;
  }
}
