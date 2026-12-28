package tiller.phone.printer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.concurrent.Executor
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.Pressed
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownQuestion

data class Asked(val action: PrinterAction, val question: ShownQuestion)

class Presses(
    private val inOrder: Executor,
    private val main: Executor,
    private val press: (PrinterAction, ShownQuestion?) -> Pressed,
    private val questionNow: (PrinterAction) -> ShownQuestion?,
    private val afterwards: () -> Unit = {},
) {
    var asked by mutableStateOf<Asked?>(null)
        private set

    var trouble by mutableStateOf<String?>(null)
        private set

    var declined by mutableStateOf(0)
        private set

    fun press(action: PrinterAction, answered: () -> Unit = {}) = send(action, null, answered)

    fun agree() {
        val (action, question) = asked ?: return

        asked = null
        send(action, question) {}
    }

    fun lookAgain() {
        val shown = asked?.takeIf { it.question.isProvisional } ?: return

        questionNow(shown.action)?.let { asked = Asked(shown.action, it) }
    }

    fun decline() {
        asked = null
        declined++
    }

    fun forgetTheTrouble() {
        trouble = null
    }

    private fun send(action: PrinterAction, agreedTo: ShownQuestion?, answered: () -> Unit) {
        inOrder.execute {
            val answer =
                try {
                    press(action, agreedTo)
                } catch (problem: MobileException) {
                    Pressed.Refused(problem.message.orEmpty()).also { main.execute { trouble = it.reason } }
                }

            main.execute {
                if (answer is Pressed.Asks) {
                    asked = Asked(action, answer.question)
                    lookAgain()
                }

                afterwards()
                answered()
            }
        }
    }
}
