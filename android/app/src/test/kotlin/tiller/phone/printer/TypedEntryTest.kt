package tiller.phone.printer

import org.junit.Assert.assertEquals
import org.junit.Test

class TypedEntryTest {
    @Test
    fun `what is shown follows the printer until something is typed`() {
        val untouched = TypedEntry()

        assertEquals("100", untouched.shown("100", null))
        assertEquals("87", untouched.shown("87", null))
        assertEquals(untouched, untouched.typing("87", "87"))
    }

    @Test
    fun `what was typed stays while the printer reports something else`() {
        val typed = TypedEntry().typing("8x", "100")

        assertEquals("8x", typed.shown("120", null))
        assertEquals("8x", typed.entered("120"))
    }

    @Test
    fun `a drag replaces what was typed and shows where the finger is`() {
        val typed = TypedEntry("fast")

        assertEquals(TypedEntry(), typed.dragged("42"))
        assertEquals("42", TypedEntry().shown("100", "42"))
        assertEquals(typed, typed.dragged(null))
    }

    @Test
    fun `what was sent follows the printer again and what was refused stays to be corrected`() {
        assertEquals(TypedEntry(), TypedEntry("87").sent(null))
        assertEquals(TypedEntry("500"), TypedEntry("500").sent("At most 200"))
    }
}
