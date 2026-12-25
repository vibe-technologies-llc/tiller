package tiller.phone.file

import java.io.ByteArrayInputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NamesTest {
    @Test
    fun `a name cannot break out of the header it is written in`() {
        assertEquals("a%22%0D%0AContent-Type: x", inAHeader("a\"\r\nContent-Type: x"))
    }

    @Test
    fun `only what another app lends is read, never a path of this phone`() {
        assertTrue(isAllowedFrom("content"))
        assertFalse(isAllowedFrom("file"))
        assertFalse(isAllowedFrom(null))
    }

    @Test
    fun `a size nobody told is counted from the file`() {
        assertEquals(5L, sizeOf(5) { error("read") })
        assertEquals(3L, sizeOf(null) { ByteArrayInputStream(byteArrayOf(1, 2, 3)) })
        assertEquals(3L, sizeOf(-1) { ByteArrayInputStream(byteArrayOf(1, 2, 3)) })
        assertNull(sizeOf(null) { null })
    }
}
