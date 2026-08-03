// Minimal function component returning JSX.
interface GreetingProps {
  name: string;
}

export function Greeting({ name }: GreetingProps) {
  return <span className="greeting">hello, {name}</span>;
}
