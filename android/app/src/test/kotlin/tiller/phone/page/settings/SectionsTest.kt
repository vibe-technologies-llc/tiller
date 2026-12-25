package tiller.phone.page.settings

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class SectionsTest {
    @Test
    fun `a printer without notices, spools or users has no section for them`() {
        val offered = offeredSections(hasNotices = false, hasSpools = false, hasUsers = false)

        assertFalse(Section.NOTICES in offered)
        assertFalse(Section.SPOOL in offered)
        assertFalse(Section.USERS in offered)
    }

    @Test
    fun `everything is offered where the printer has it, in one order`() {
        val offered = offeredSections(hasNotices = true, hasSpools = true, hasUsers = true)

        assertEquals(Section.entries, offered)
    }
}
