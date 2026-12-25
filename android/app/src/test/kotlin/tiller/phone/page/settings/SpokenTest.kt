package tiller.phone.page.settings

import org.junit.Assert.assertEquals
import org.junit.Test

class SpokenTest {
    @Test
    fun `a button is read out with the name of what it acts on`() {
        assertEquals("Delete PLA", spokenOf("Delete", "PLA"))
    }

    @Test
    fun `a name the label already has is not said twice`() {
        assertEquals("Delete the theme Workshop", spokenOf("Delete the theme Workshop", "Workshop"))
    }
}
