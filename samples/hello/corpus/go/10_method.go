package corpus

type Counter struct {
	value int
}

func (c *Counter) Inc() int {
	c.value++
	return c.value
}
