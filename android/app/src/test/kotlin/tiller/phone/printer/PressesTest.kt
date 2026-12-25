package tiller.phone.printer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.Pressed
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownQuestion

class PressesTest {
    private val inOrder = Waiting()
    private val main = Waiting()
    private val pressed = mutableListOf<Pair<PrinterAction, ShownQuestion?>>()
    private val question = ShownQuestion("Cancel benchy.gcode?", "It cannot be resumed.", "Cancel it", "Keep printing", false)
    private var answer: (ShownQuestion?) -> Pressed = { Pressed.Sent }
    private var questionNow: ShownQuestion? = null

    private val presses =
        Presses(
            inOrder,
            main,
            { action, agreed ->
                pressed += action to agreed
                answer(agreed)
            },
            { questionNow },
        )

    @Test
    fun `a press leaves the main thread before it does anything`() {
        presses.press(PrinterAction.Pause)

        assertTrue(pressed.isEmpty())

        runAll()

        assertEquals(listOf(PrinterAction.Pause to null), pressed)
        assertNull(presses.asked)
    }

    @Test
    fun `the very question that was asked is given back with the yes`() {
        answer = { agreed -> if (agreed == question) Pressed.Sent else Pressed.Asks(question) }

        presses.press(PrinterAction.Cancel)
        runAll()

        assertEquals(Asked(PrinterAction.Cancel, question), presses.asked)

        presses.agree()
        runAll()

        assertEquals(listOf(PrinterAction.Cancel to null, PrinterAction.Cancel to question), pressed)
        assertNull(presses.asked)
    }

    @Test
    fun `a no sends nothing`() {
        answer = { Pressed.Asks(question) }

        presses.press(PrinterAction.Cancel)
        runAll()
        presses.decline()
        presses.agree()
        runAll()

        assertNull(presses.asked)
        assertEquals(1, pressed.size)
    }

    @Test
    fun `two yeses to one question are one press`() {
        answer = { agreed -> if (agreed == null) Pressed.Asks(question) else Pressed.Sent }

        presses.press(PrinterAction.Cancel)
        runAll()
        presses.agree()
        presses.agree()
        runAll()

        assertEquals(2, pressed.size)
    }

    @Test
    fun `a yes to a question that changed since is asked again`() {
        val changed = question.copy(title = "Cancel bracket.gcode?")

        answer = { agreed -> Pressed.Asks(if (agreed == null) question else changed) }

        presses.press(PrinterAction.Cancel)
        runAll()
        presses.agree()
        runAll()

        assertEquals(changed, presses.asked?.question)
    }

    @Test
    fun `what was found out before the question came up is not missed`() {
        val settled = question.copy(consequence = "Nothing speaks against it.")

        answer = { Pressed.Asks(question.copy(isProvisional = true)) }
        questionNow = settled

        presses.lookAgain()
        presses.press(PrinterAction.Cancel)
        runAll()

        assertEquals(settled, presses.asked?.question)
    }

    @Test
    fun `a provisional question follows what is found out and a settled one stays`() {
        val provisional = question.copy(isProvisional = true)
        val settled = question.copy(consequence = "Nothing speaks against it.")

        answer = { Pressed.Asks(provisional) }
        presses.press(PrinterAction.Cancel)
        runAll()

        questionNow = settled
        presses.lookAgain()

        assertEquals(settled, presses.asked?.question)

        questionNow = provisional
        presses.lookAgain()

        assertEquals(settled, presses.asked?.question)
    }

    @Test
    fun `an action that cannot be sent at all says why`() {
        answer = { throw MobileException.NotAnAddress("This is not an address.") }

        presses.press(PrinterAction.Pause)
        runAll()

        assertEquals("This is not an address.", presses.trouble)

        presses.forgetTheTrouble()

        assertNull(presses.trouble)
    }

    private fun runAll() {
        do {
            val done = inOrder.runAll() + main.runAll()
        } while (done > 0)
    }
}
