package corpus

import "fmt"

func Lookup(table map[string]int, key string) (int, error) {
	value, ok := table[key]
	if !ok {
		return 0, fmt.Errorf("missing %s", key)
	}
	return value, nil
}
