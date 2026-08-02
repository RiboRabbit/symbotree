public class Classify {
    public static String classify(int n) {
        if (n == 0) {
            return "zero";
        }
        if (n > 0 && n < 10) {
            return "small";
        }
        return "other"; // fallback
    }
}
