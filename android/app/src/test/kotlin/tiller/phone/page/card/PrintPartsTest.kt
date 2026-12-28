package tiller.phone.page.card

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownButton
import uniffi.tiller_mobile.ShownPart

class PrintPartsTest {
    @Test
    fun focusMovesToSummaryOnlyWhenAnOpenPartLosesItsButton() {
        val before = listOf(part("BRACKET_LEFT", isLeftOut = false), part("BRACKET_RIGHT", isLeftOut = false))
        val after = listOf(part("BRACKET_LEFT", isLeftOut = false), part("BRACKET_RIGHT", isLeftOut = true))
        val previous = partsWithButtons(before)

        assertEquals(setOf("BRACKET_LEFT", "BRACKET_RIGHT"), previous)
        assertFalse(aPartWasLeftOut(emptySet(), before))
        assertFalse(aPartWasLeftOut(emptySet(), after))
        assertFalse(aPartWasLeftOut(previous, before))
        assertTrue(aPartWasLeftOut(previous, after))
        assertFalse(aPartWasLeftOut(partsWithButtons(after), after))
    }

    private fun part(name: String, isLeftOut: Boolean): ShownPart =
        ShownPart(
            name = name,
            isLeftOut = isLeftOut,
            isCurrent = false,
            state = if (isLeftOut) "Left out" else null,
            leaveOut = ShownButton(label = "Leave out", action = PrinterAction.LeaveOut(name), refused = null, isWaiting = false),
            spoken = "Leave out $name",
        )
}
