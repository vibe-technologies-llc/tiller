package tiller.phone.viewer

import org.junit.Assert.assertEquals
import org.junit.Test

class FingersTest {
    private val told = mutableListOf<String>()
    private val fingers =
        Fingers(
            { finger, x, y -> told += "take $finger ${x.toInt()} ${y.toInt()}" },
            { finger, x, y -> told += "move $finger ${x.toInt()} ${y.toInt()}" },
            { finger -> told += "let go $finger" },
        )

    @Test
    fun `a finger is taken, moved and let go`() {
        fingers.touched(1, wasDown = false, isDown = true, x = 1.0, y = 2.0)
        fingers.touched(1, wasDown = true, isDown = true, x = 3.0, y = 4.0)
        fingers.touched(1, wasDown = true, isDown = false, x = 3.0, y = 4.0)

        assertEquals(listOf("take 1 1 2", "move 1 3 4", "let go 1"), told)
    }

    @Test
    fun `a cancelled touch lets every finger go`() {
        fingers.touched(1, wasDown = false, isDown = true, x = 0.0, y = 0.0)
        fingers.touched(2, wasDown = false, isDown = true, x = 9.0, y = 9.0)
        fingers.letAllGo()
        fingers.letAllGo()

        assertEquals(listOf("take 1 0 0", "take 2 9 9", "let go 1", "let go 2"), told)
    }

    @Test
    fun `a finger that was not taken is not moved`() {
        fingers.touched(3, wasDown = true, isDown = true, x = 1.0, y = 1.0)
        fingers.touched(3, wasDown = true, isDown = false, x = 1.0, y = 1.0)

        assertEquals(emptyList<String>(), told)
    }
}
