// Module surface: typed constants, an abstract base and a JSX-returning leaf.
import type { Theme } from "./08_context";

export const TONES = ["neutral", "warning", "error"] as const;

export type Tone = (typeof TONES)[number];

export abstract class Renderer {
  abstract tone(): Tone;

  className(theme: Theme): string {
    return `${theme.name}-${this.tone()}`;
  }
}

export function Chip({ tone }: { tone: Tone }) {
  return <span data-tone={tone}>{tone}</span>;
}
