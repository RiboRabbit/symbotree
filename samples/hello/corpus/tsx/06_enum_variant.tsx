// Enum-driven rendering with an exhaustive switch.
export enum Severity {
  Info = "info",
  Warning = "warning",
  Error = "error",
}

export function Banner({ severity }: { severity: Severity }) {
  switch (severity) {
    case Severity.Error:
      return <div role="alert">error</div>;
    case Severity.Warning:
      return <div role="status">warning</div>;
    default:
      return <div>info</div>;
  }
}
