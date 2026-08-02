package corpus

import "math"

type Point struct {
	X float64
	Y float64
}

func (p Point) Length() float64 {
	return math.Hypot(p.X, p.Y)
}
