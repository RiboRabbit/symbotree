fun classify(n: Int): String = when {
    n == 0 -> "zero"
    n in 1..9 -> "small"
    else -> "other" // fallback
}
