// Greeting helper with an explicit return type.
export function greet(name: string): string {
  return `hello, ${name}`;
}

const salutation: string = greet("symbotree");
console.log(salutation);
