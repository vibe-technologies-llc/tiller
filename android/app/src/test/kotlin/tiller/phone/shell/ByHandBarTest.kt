package tiller.phone.shell

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ByHandBarTest {
    @Test
    fun `the bar is hidden when no manual probe is active`() {
        PageHere.entries.forEach { page ->
            assertFalse(showsByHandBar(isActive = false, isAtThePrinters = false, isAskingToSignIn = false, page = page))
        }
    }

    @Test
    fun `the bar is hidden on bed mesh, printers, and login`() {
        assertFalse(
            showsByHandBar(isActive = true, isAtThePrinters = false, isAskingToSignIn = false, page = PageHere.BED_MESH)
        )
        assertFalse(
            showsByHandBar(isActive = true, isAtThePrinters = true, isAskingToSignIn = false, page = PageHere.DASHBOARD)
        )
        assertFalse(
            showsByHandBar(isActive = true, isAtThePrinters = false, isAskingToSignIn = true, page = PageHere.DASHBOARD)
        )
    }

    @Test
    fun `the bar stands on every other page while active`() {
        PageHere.entries
            .filter { it != PageHere.BED_MESH }
            .forEach { page ->
                assertTrue(
                    page.slug,
                    showsByHandBar(isActive = true, isAtThePrinters = false, isAskingToSignIn = false, page = page),
                )
            }
    }
}
