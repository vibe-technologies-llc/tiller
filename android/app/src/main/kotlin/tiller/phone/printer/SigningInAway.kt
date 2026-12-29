package tiller.phone.printer

import android.content.Intent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.concurrent.Executor
import tiller.phone.store.SavedPrinter

fun signInAnswer(action: String?, link: String?, flags: Int, ownScheme: String): String? {
    val isAnew = flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0

    return link?.takeIf { action == Intent.ACTION_VIEW && isAnew && it.startsWith("$ownScheme://") }
}

interface Errand {
    fun answer(link: String): String?

    fun cancel()
}

interface ErrandListener<T> {
    fun openPage(url: String)

    fun signedIn(pass: T)

    fun failed(words: String)
}

sealed interface AwayStep {
    data object Asking : AwayStep

    data class InTheBrowser(val page: String, val problem: String? = null) : AwayStep

    data class SetBack(val words: String) : AwayStep
}

class SigningInAway(val printer: SavedPrinter) {
    var step by mutableStateOf<AwayStep>(AwayStep.Asking)

    val awayAddress = printer.away ?: printer.address
}

class CloudflareEntry<T>(
    private val start: (String, ErrandListener<T>) -> Errand,
    private val browse: (String) -> Boolean,
    private val main: Executor,
    private val noBrowser: String,
    private val interrupted: String,
    private val signedIn: (SavedPrinter, T) -> Unit,
) {
    var current by mutableStateOf<SigningInAway?>(null)
        private set

    private var errand: Errand? = null
    private var isAnswered = false

    val waitsFor: String?
        get() = current?.takeIf { it.step !is AwayStep.SetBack }?.printer?.id

    fun begin(printer: SavedPrinter) {
        cancel()

        val signing = SigningInAway(printer)

        current = signing

        try {
            errand = start(signing.awayAddress, listenerOf(signing))
        } catch (problem: Exception) {
            signing.step = AwayStep.SetBack(problem.message.orEmpty())
        }
    }

    fun again() {
        current?.printer?.let(::begin)
    }

    fun openThePageAgain() {
        val signing = current ?: return
        val step = signing.step as? AwayStep.InTheBrowser ?: return

        open(signing, step.page)
    }

    fun answer(link: String) {
        val signing = current ?: return
        val step = signing.step as? AwayStep.InTheBrowser ?: return
        val waiting = errand?.takeUnless { isAnswered } ?: return
        val problem = waiting.answer(link)

        isAnswered = problem == null
        signing.step = step.copy(problem = problem)
    }

    fun cancel() {
        end()
        current = null
    }

    fun wasInterrupted(printer: SavedPrinter) {
        cancel()
        current = SigningInAway(printer).apply { step = AwayStep.SetBack(interrupted) }
    }

    private fun end() {
        errand?.cancel()
        errand = null
        isAnswered = false
    }

    private fun open(signing: SigningInAway, page: String) {
        if (!browse(page)) {
            end()
            signing.step = AwayStep.SetBack(noBrowser)
        }
    }

    private fun listenerOf(signing: SigningInAway) =
        object : ErrandListener<T> {
            override fun openPage(url: String) = whileWaiting {
                signing.step = AwayStep.InTheBrowser(url)
                open(signing, url)
            }

            override fun signedIn(pass: T) = whileWaiting {
                cancel()
                signedIn(signing.printer, pass)
            }

            override fun failed(words: String) = whileWaiting {
                end()
                signing.step = AwayStep.SetBack(words)
            }

            private fun whileWaiting(act: () -> Unit) =
                main.execute {
                    if (current === signing && signing.step !is AwayStep.SetBack) {
                        act()
                    }
                }
        }
}
