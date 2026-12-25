package tiller.phone.film

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class StillShownTest {
    @Test
    fun aFilmStaysOpenWhileTheListIsReadAgainAndClosesOnceItIsGone() {
        val boat = "boat.mp4"

        val listed = stillShown(listOf(boat), null) { it == boat }
        val readAgain = stillShown(emptyList(), boat) { it == boat }
        val deleted = stillShown(listOf("long.mp4"), boat) { it == boat }
        val another = stillShown(emptyList(), boat) { it == "long.mp4" }

        assertEquals(boat, listed)
        assertEquals(boat, readAgain)
        assertNull(deleted)
        assertNull(another)
    }
}
