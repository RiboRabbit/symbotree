// Conditional rendering over a discriminated union of view states.
export type ViewState =
  | { kind: "empty" }
  | { kind: "error"; message: string }
  | { kind: "list"; items: readonly string[] };

export function View({ state }: { state: ViewState }) {
  if (state.kind === "empty") {
    return <p>nothing here</p>;
  }
  if (state.kind === "error") {
    return <p role="alert">{state.message}</p>;
  }
  return (
    <ul>
      {state.items.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}
