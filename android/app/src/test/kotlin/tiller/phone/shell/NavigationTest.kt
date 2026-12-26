package tiller.phone.shell

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NavigationTest {
    @Test
    fun `back from a page beyond the bar goes to the page of the bar left last`() {
        assertEquals(PageHere.FILES, backFrom(PageHere.QUEUE, PageHere.FILES))
        assertEquals(PageHere.DASHBOARD, backFrom(PageHere.HISTORY, PageHere.DASHBOARD))
    }

    @Test
    fun `back from a page of the bar goes to the dashboard, and from there out`() {
        assertEquals(PageHere.DASHBOARD, backFrom(PageHere.CAMERAS, PageHere.CAMERAS))
        assertNull(backFrom(PageHere.DASHBOARD, PageHere.DASHBOARD))
    }

    @Test
    fun `the four most used pages are in the bar`() {
        val inTheBar = PageHere.entries.filter(PageHere::isInTheBar).map(PageHere::slug)

        assertEquals(listOf("dashboard", "files", "console", "cameras"), inTheBar)
    }

    @Test
    fun `notices stand above while typing and always on the console`() {
        assertTrue(areNoticesAbove(isTyping = true, isAtThePrinters = false, page = PageHere.DASHBOARD))
        assertTrue(areNoticesAbove(isTyping = true, isAtThePrinters = true, page = PageHere.DASHBOARD))
        assertTrue(areNoticesAbove(isTyping = false, isAtThePrinters = false, page = PageHere.CONSOLE))
        assertFalse(areNoticesAbove(isTyping = false, isAtThePrinters = true, page = PageHere.CONSOLE))
        assertFalse(areNoticesAbove(isTyping = false, isAtThePrinters = false, page = PageHere.DASHBOARD))
    }
}
