// Decorator factories over a service class (experimentalDecorators style).
function logged(target: unknown, key: string): void {
  console.log(`instrumented ${key}`);
}

function service(name: string) {
  return function <T extends { new (...args: never[]): object }>(ctor: T): T {
    console.log(`registered ${name}`);
    return ctor;
  };
}

@service("risk")
export class RiskService {
  @logged
  check(exposureMinor: number): boolean {
    return exposureMinor <= 1_000_000;
  }
}
