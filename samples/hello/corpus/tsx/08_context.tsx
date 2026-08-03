// Context-shaped contract: an interface plus a provider component.
export interface Theme {
  readonly name: string;
  readonly dense: boolean;
}

export const DEFAULT_THEME: Theme = { name: "light", dense: false };

export function ThemeProvider({
  theme = DEFAULT_THEME,
  children,
}: {
  theme?: Theme;
  children?: unknown;
}) {
  return <div data-theme={theme.name}>{children as never}</div>;
}
