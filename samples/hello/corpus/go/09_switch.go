package corpus

func Classify(n int) string {
	switch {
	case n == 0:
		return "zero"
	case n > 0 && n < 10:
		return "small"
	default:
		return "other" // fallback
	}
}
