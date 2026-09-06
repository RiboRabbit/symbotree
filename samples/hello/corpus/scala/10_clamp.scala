// Clamp.
object Clamp {
  def apply(value: Int, lo: Int, hi: Int): Int =
    value.max(lo).min(hi)
}
