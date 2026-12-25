package tiller.phone.printer

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.tiller_mobile.PrinterCommandLineInterface
import uniffi.tiller_mobile.ShownCommandLine

private class PretendCommands : PrinterCommandLineInterface {
    val told = mutableListOf<String>()
    var text = ""
    var cursor = 0u
    var older = "G28"
    var completed = "BED_MESH_CALIBRATE "
    var isReached = false

    override fun shown() = ShownCommandLine("Command", "G-code or a macro", "Send", "Suggestions", text, cursor, emptyList(), null, null, null)

    override fun typed(text: String, cursor: UInt) {
        told += "typed $text at $cursor"
        this.text = text
        this.cursor = cursor
        isReached = false
    }

    override fun put(text: String) = write(text)

    override fun up() = write(older)

    override fun down() = write("")

    override fun take(index: UInt): Boolean {
        write(completed)

        return true
    }

    override fun enter(): String? {
        if (isReached) {
            write(completed)
            return null
        }

        return text.ifBlank { null }
    }

    override fun sent() {
        told += "sent"
        write("")
    }

    private fun write(line: String) {
        text = line
        cursor = line.length.toUInt()
    }
}

class CommandDraftTest {
    private val commands = PretendCommands()
    private val typed = mutableStateOf(TextFieldValue("M117 hi", TextRange(4)))
    private val draft = CommandDraft(commands, typed)

    @Test
    fun `what was typed before is handed back with its cursor`() {
        assertEquals(listOf("typed M117 hi at 4"), commands.told)
    }

    @Test
    fun `moving the cursor alone tells nothing`() {
        draft.type(TextFieldValue("M117 hi", TextRange(1)))

        assertEquals(1, commands.told.size)
    }

    @Test
    fun `an earlier command is written into the field with the cursor at its end`() {
        draft.older()

        assertEquals("G28", draft.value.text)
        assertEquals(TextRange(3), draft.value.selection)
    }

    @Test
    fun `a suggestion that was taken stands in the field`() {
        draft.take(0)

        assertEquals("BED_MESH_CALIBRATE ", draft.value.text)
        assertEquals(TextRange(19), draft.value.selection)
    }

    @Test
    fun `the button sends what is typed, not the suggestion reached`() {
        commands.isReached = true

        assertEquals("M117 hi", draft.send())
    }

    @Test
    fun `the keyboard's enter takes the suggestion reached`() {
        commands.isReached = true

        assertNull(draft.enter())
        assertEquals("BED_MESH_CALIBRATE ", draft.value.text)
    }

    @Test
    fun `what went is cleared, unless something else has been typed meanwhile`() {
        draft.type(TextFieldValue("G0"))
        draft.sent("M117 hi")

        assertEquals("G0", draft.value.text)

        draft.sent("G0")

        assertEquals("", draft.value.text)
        assertEquals("sent", commands.told.last())
    }

    @Test
    fun `an answer after the page is gone does not call what was let go`() {
        draft.close()
        draft.sent("M117 hi")

        assertEquals("", draft.value.text)
        assertEquals(listOf("typed M117 hi at 4"), commands.told)
    }
}
