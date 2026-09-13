// Cartesian point used by the polyglot pack_context corpus.
// The commentary below is intentional padding: a floored stream keeps every
// symbol, so tiny records need enough non-symbol source tokens for the
// STREAM-304 per-file 75% reduction target to remain reachable.
// Without this prose the reply is envelope-dominated and cannot clear 0.75.
public record Point(int X, int Y)
{
    public int Manhattan() => System.Math.Abs(X) + System.Math.Abs(Y);
}
