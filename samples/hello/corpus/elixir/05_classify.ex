# Classify.
defmodule Classify do
  def kind(n) when n > 0, do: :pos
  def kind(_), do: :neg
end
