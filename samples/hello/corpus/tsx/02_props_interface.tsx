// Props contract with optional members and a nested child element.
export interface BadgeProps {
  label: string;
  tone?: "neutral" | "warning";
  onDismiss?: () => void;
}

export function Badge({ label, tone = "neutral", onDismiss }: BadgeProps) {
  return (
    <span data-tone={tone}>
      {label}
      <button type="button" onClick={onDismiss}>
        x
      </button>
    </span>
  );
}
