// Clamp.
public static class Clamp {
    public static int Apply(int value, int lo, int hi) =>
        value < lo ? lo : value > hi ? hi : value;
}
