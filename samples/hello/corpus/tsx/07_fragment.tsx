// Fragment + mapped rows, with a type alias for the row shape.
export type Row = {
  id: string;
  amountMinor: number;
};

export function Rows({ rows }: { rows: readonly Row[] }) {
  return (
    <>
      {rows.map((row) => (
        <tr key={row.id}>
          <td>{row.id}</td>
          <td>{row.amountMinor}</td>
        </tr>
      ))}
    </>
  );
}
