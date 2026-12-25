package tiller.phone.printer

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import uniffi.tiller_mobile.PrinterCommandLineInterface
import uniffi.tiller_mobile.ShownCommandLine

class CommandDraft(
    private val commands: PrinterCommandLineInterface,
    private val typed: MutableState<TextFieldValue>,
) {
    var shown by mutableStateOf(handedBack())
        private set

    private var isClosed = false

    val value: TextFieldValue
        get() = typed.value

    fun type(value: TextFieldValue) {
        val isNewText = value.text != typed.value.text

        typed.value = value

        if (isNewText) {
            shown = handedBack()
        }
    }

    fun older() {
        commands.up()
        followTheText()
    }

    fun newer() {
        commands.down()
        followTheText()
    }

    fun take(index: Int) {
        if (commands.take(index.toUInt())) {
            shown = commands.shown()
            put(shown)
        }
    }

    fun enter(): String? {
        val script = commands.enter()

        followTheText()

        return script
    }

    fun send(): String? {
        shown = handedBack()

        return enter()
    }

    fun sent(text: String) {
        if (typed.value.text != text) {
            return
        }

        typed.value = TextFieldValue()

        if (!isClosed) {
            commands.sent()
            shown = commands.shown()
        }
    }

    fun close() {
        isClosed = true
        (commands as? AutoCloseable)?.close()
    }

    private fun handedBack(): ShownCommandLine {
        commands.typed(typed.value.text, typed.value.selection.end.toUInt())

        return commands.shown()
    }

    private fun followTheText() {
        shown = commands.shown()

        if (shown.text != typed.value.text) {
            put(shown)
        }
    }

    private fun put(line: ShownCommandLine) {
        typed.value = TextFieldValue(line.text, TextRange(line.cursor.toInt()))
    }
}
