package tiller.phone.viewer

import kotlin.math.floor
import kotlin.math.sqrt

private const val LONGEST_SIDE = 4096
private const val MOST_PIXELS = 4096.0 * 2048.0
private const val HIGHEST_DENSITY = 10.0

data class PictureSize(val width: Int, val height: Int, val density: Double) {
    fun atX(x: Float, shownWidth: Int): Double = x.toDouble() * width / shownWidth.coerceAtLeast(1)

    fun atY(y: Float, shownHeight: Int): Double = y.toDouble() * height / shownHeight.coerceAtLeast(1)
}

fun pictureSizeFor(width: Int, height: Int, density: Float): PictureSize? {
    if (width < 1 || height < 1 || !(density > 0)) {
        return null
    }

    val byTheSides = LONGEST_SIDE.toDouble() / maxOf(width, height)
    val byTheArea = sqrt(MOST_PIXELS / (width.toDouble() * height))
    val scale = minOf(1.0, byTheSides, byTheArea)
    val scaled = { side: Int -> floor(side * scale).toInt().coerceIn(1, LONGEST_SIDE) }

    return PictureSize(scaled(width), scaled(height), (density * scale).coerceAtMost(HIGHEST_DENSITY))
}
