package corpus

func FanIn(ch <-chan int) int {
	total := 0
	for value := range ch {
		total += value // drain channel
	}
	return total
}
