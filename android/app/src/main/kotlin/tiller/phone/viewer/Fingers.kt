package tiller.phone.viewer

class Fingers(
    private val take: (Int, Double, Double) -> Unit,
    private val move: (Int, Double, Double) -> Unit,
    private val letGo: (Int) -> Unit,
) {
    private val held = mutableSetOf<Int>()

    fun touched(finger: Int, wasDown: Boolean, isDown: Boolean, x: Double, y: Double) {
        when {
            isDown && !wasDown -> {
                held += finger
                take(finger, x, y)
            }

            isDown -> if (finger in held) move(finger, x, y)
            else -> if (held.remove(finger)) letGo(finger)
        }
    }

    fun letAllGo() {
        held.forEach(letGo)
        held.clear()
    }
}
