# Clamp.
defmodule Clamp do
  def apply(value, lo, hi), do: max(lo, min(value, hi))
end
