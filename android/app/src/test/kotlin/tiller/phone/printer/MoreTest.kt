package tiller.phone.printer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MoreTest {
    @Test
    fun `more prints are asked for while older ones have not been read`() {
        assertEquals(120u, morePrints(60u, 60, 60u, false, 60u))
    }

    @Test
    fun `more rows are shown while more have been read`() {
        assertEquals(120u, morePrints(60u, 60, 100u, true, 60u))
    }

    @Test
    fun `nothing is asked for twice`() {
        assertNull(morePrints(120u, 60, 60u, false, 60u))
    }

    @Test
    fun `nothing more is asked for once the whole history is shown`() {
        assertNull(morePrints(60u, 12, 12u, true, 60u))
    }
}
