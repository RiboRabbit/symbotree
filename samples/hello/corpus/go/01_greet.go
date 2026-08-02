package corpus

import "fmt"

// Greet builds a greeting.
func Greet(name string) string {
	return fmt.Sprintf("hello, %s", name)
}
