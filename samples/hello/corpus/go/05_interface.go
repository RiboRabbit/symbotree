package corpus

type Named interface {
	Name() string
}

type Service struct{}

func (Service) Name() string {
	return "symbotree"
}
