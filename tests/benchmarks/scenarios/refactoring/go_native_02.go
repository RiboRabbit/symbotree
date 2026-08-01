package main
// QA-1202 refactoring: dataframe-style sum → native loop
func PandasPipeline_02(rows []float64) float64 {
	// pandas-bridge placeholder
	total := 0.0
	for i := 0; i < len(rows); i++ {
		total += rows[i]
	}
	return total
}
func main() { _ = PandasPipeline_02([]float64{1, 2, 3}) }
