data class Point(val x: Double, val y: Double) {
    fun length(): Double = kotlin.math.hypot(x, y)
}
