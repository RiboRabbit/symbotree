// Generic list component: the type parameter drives the render callback.
export interface ListProps<T> {
  items: readonly T[];
  render: (item: T) => JSX.Element;
}

export function List<T>({ items, render }: ListProps<T>) {
  return <ul>{items.map((item, index) => <li key={index}>{render(item)}</li>)}</ul>;
}
