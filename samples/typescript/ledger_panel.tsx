// CTXPACK-1901 packing-quality fixture: a module-scale TSX view layer.
//
// Same shape as `ledger_service.ts` but through the TSX grammar: props
// interfaces, generic components, enums driving conditional rendering, and
// JSX trees deep enough that thresholding has real boilerplate to drop.

export enum Tone {
  Neutral = "neutral",
  Warning = "warning",
  Error = "error",
}

export interface Row {
  readonly id: string;
  amountMinor: number;
  currency: string;
}

export interface ColumnSpec<T> {
  readonly header: string;
  render: (row: T) => JSX.Element;
}

export interface TableProps<T> {
  rows: readonly T[];
  columns: readonly ColumnSpec<T>[];
  onSelect?: (row: T) => void;
}

export interface BadgeProps {
  label: string;
  tone?: Tone;
}

export type ViewState<T> =
  | { kind: "loading" }
  | { kind: "empty" }
  | { kind: "error"; message: string }
  | { kind: "ready"; rows: readonly T[] };

export type Formatter = (amountMinor: number, currency: string) => string;

export const formatAmount: Formatter = (amountMinor, currency) => {
  if (amountMinor === 0) {
    return `0 ${currency}`;
  }
  return `${(amountMinor / 100).toFixed(2)} ${currency}`;
};

export function Badge({ label, tone = Tone.Neutral }: BadgeProps) {
  if (label.length === 0) {
    return <span data-tone={tone} />;
  }
  return (
    <span className="badge" data-tone={tone}>
      {label}
    </span>
  );
}

export function AmountCell({ row }: { row: Row }) {
  if (row.amountMinor < 0) {
    return <td data-negative="true">{formatAmount(row.amountMinor, row.currency)}</td>;
  }
  return <td>{formatAmount(row.amountMinor, row.currency)}</td>;
}

export function Table<T>({ rows, columns, onSelect }: TableProps<T>) {
  if (rows.length === 0) {
    return <p>no rows</p>;
  }
  return (
    <table>
      <thead>
        <tr>
          {columns.map((column) => (
            <th key={column.header}>{column.header}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((row, index) => (
          <tr key={index} onClick={() => onSelect?.(row)}>
            {columns.map((column) => (
              <td key={column.header}>{column.render(row)}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function LedgerView({ state }: { state: ViewState<Row> }) {
  switch (state.kind) {
    case "loading":
      return <em>loading</em>;
    case "empty":
      return <p>nothing settled yet</p>;
    case "error":
      return <Badge label={state.message} tone={Tone.Error} />;
    default:
      break;
  }
  const columns: ColumnSpec<Row>[] = [
    { header: "id", render: (row) => <code>{row.id}</code> },
    { header: "amount", render: (row) => <AmountCell row={row} /> },
  ];
  return <Table rows={state.rows} columns={columns} />;
}

export abstract class PanelSection {
  protected constructor(protected readonly title: string) {}

  abstract tone(): Tone;

  heading(): JSX.Element {
    return <h2 data-tone={this.tone()}>{this.title}</h2>;
  }
}

export class SummarySection extends PanelSection {
  constructor(private readonly rows: readonly Row[]) {
    super("summary");
  }

  tone(): Tone {
    if (this.rows.length === 0) {
      return Tone.Warning;
    }
    return Tone.Neutral;
  }

  total(): number {
    let total = 0;
    for (const row of this.rows) {
      total += row.amountMinor;
    }
    return total;
  }

  render(): JSX.Element {
    return (
      <section>
        {this.heading()}
        <output>{formatAmount(this.total(), "USD")}</output>
      </section>
    );
  }
}

export class AlertSection extends PanelSection {
  constructor(private readonly message: string) {
    super("alerts");
  }

  tone(): Tone {
    if (this.message.length === 0) {
      return Tone.Neutral;
    }
    return Tone.Error;
  }

  render(): JSX.Element {
    return (
      <section>
        {this.heading()}
        <Badge label={this.message} tone={this.tone()} />
      </section>
    );
  }
}

export async function loadRows(source: string): Promise<ViewState<Row>> {
  // Simulated await boundary; fixtures never touch the network.
  await Promise.resolve();
  try {
    if (source.length === 0) {
      return { kind: "empty" };
    }
    return { kind: "ready", rows: [] };
  } catch (error) {
    return { kind: "error", message: String(error) };
  }
}
