package tiller.phone.page.card

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownButton
import uniffi.tiller_mobile.ShownPart

class PrintPartsTest {
    private val before = listOf(part("BRACKET_LEFT", isLeftOut = false), part("BRACKET_RIGHT", isLeftOut = false))
    private val after = listOf(part("BRACKET_LEFT", isLeftOut = false), part("BRACKET_RIGHT", isLeftOut = true))
    private val previous = partsWithButtons(before)

    @Test
    fun ownPressMovesFocusToSummary() {
        assertEquals(setOf("BRACKET_LEFT", "BRACKET_RIGHT"), previous)
        assertTrue(shouldFocusSummary(previous, after, pressedPart = "BRACKET_RIGHT", focusedPart = null))
        assertFalse(shouldFocusSummary(previous, before, pressedPart = "BRACKET_RIGHT", focusedPart = null))
    }

    @Test
    fun focusOnTheRowsButtonMovesFocusToSummary() {
        assertTrue(shouldFocusSummary(previous, after, pressedPart = null, focusedPart = "BRACKET_RIGHT"))
        assertFalse(shouldFocusSummary(previous, before, pressedPart = null, focusedPart = "BRACKET_RIGHT"))
    }

    @Test
    fun somebodyElsesLeaveOutDoesNotStealFocusFromAnotherField() {
        assertFalse(shouldFocusSummary(previous, after, pressedPart = null, focusedPart = null))
        assertFalse(shouldFocusSummary(previous, after, pressedPart = null, focusedPart = "BRACKET_LEFT"))
    }

    @Test
    fun somebodyElsesLeaveOutDoesNotMoveFocusWhenNothingIsFocused() {
        assertFalse(shouldFocusSummary(previous, after, pressedPart = null, focusedPart = null))
        assertFalse(shouldFocusSummary(emptySet(), after, pressedPart = null, focusedPart = null))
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
