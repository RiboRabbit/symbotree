// Class component with typed props and state.
interface CounterProps {
  step: number;
}

interface CounterState {
  total: number;
}

export class Counter {
  private state: CounterState = { total: 0 };

  constructor(private readonly props: CounterProps) {}

  increment(): void {
    this.state = { total: this.state.total + this.props.step };
  }

  render() {
    return <output>{this.state.total}</output>;
  }
}
