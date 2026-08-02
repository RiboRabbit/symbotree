package corpus

// Unique preserves first-seen order.
func Unique(items []string) []string {
	seen := map[string]bool{}
	out := make([]string, 0, len(items))
	for _, item := range items {
		if seen[item] {
			continue // skip duplicates
		}
		seen[item] = true
		out = append(out, item)
	}
	return out
}
