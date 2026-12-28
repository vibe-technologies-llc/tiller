package tiller.phone.printer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import tiller.phone.file.Documents
import tiller.phone.file.Transfers
import tiller.phone.film.FilmReel
import tiller.phone.log.LogReel
import tiller.phone.picture.Pictures
import tiller.phone.store.SavedPrinter
import tiller.phone.viewer.ToolpathReel
import tiller.phone.viewer.fetchToolpaths
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.Pressed
import uniffi.tiller_mobile.PrinterArea
import uniffi.tiller_mobile.PrinterConnection
import uniffi.tiller_mobile.PrinterCredential

private val SEEN_BY_A_TRANSFER = setOf(PrinterArea.STANDING, PrinterArea.FILES, PrinterArea.PRINT)

private fun oneAfterAnotherUntilLeft() =
    ThreadPoolExecutor(
        1,
        1,
        0,
        TimeUnit.MILLISECONDS,
        LinkedBlockingQueue(),
        { work -> Thread(work, "pressing") },
        ThreadPoolExecutor.DiscardPolicy(),
    )

class Line(
    val saved: SavedPrinter,
    private val hands: Hands,
    val films: FilmReel,
    documents: Documents,
    logsFolder: java.io.File,
    private val told: (Line, PrinterArea) -> Unit,
    keptCredential: String? = null,
) {
    private val handOver = HandOver(hands.main, ::hear)
    private val inOrder = oneAfterAnotherUntilLeft()
    private val credential = keptCredential?.let(::understood)

    val keptCredentialWasRejected = keptCredential != null && credential == null

    val printer: PrinterConnection =
        PrinterConnection(
            saved.name,
            saved.address,
            null,
            credential,
            null,
            saved.likeness,
            handOver,
        )
    val showing: Showing
    val presses: Presses = Presses(inOrder, hands.main, printer::press, { printer.offer(it).question }) { showNow() }
    val pictures = Pictures(printer::urlOf, printer::urlForPicture, saved.authority)
    val transfers = Transfers(printer.transfers(), documents, hands.main, saved.authority, printer::urlToCarry)
    val logs = LogReel(logsFolder, Executors.newSingleThreadExecutor { work -> Thread(work, "logs") }, hands.main, pictures)
    val forms = Forms { form -> ask(form::close) }
    private val toolpaths = ToolpathReel(Executors.newCachedThreadPool { work -> Thread(work, "toolpaths") })

    var connections by mutableIntStateOf(0)
        private set

    var troubleOfConnecting by mutableStateOf<String?>(null)
        private set

    var troubleOfSignIn by mutableStateOf<String?>(null)

    init {
        saved.authority?.let(printer::trustTheKeptAuthorities)
        keepTheTime()
        printer.readSettings()
        showing = Showing(printer)
    }

    fun connect() {
        hands.keeping.execute {
            val trouble =
                try {
                    keepTheTime()
                    printer.connect()
                    printer.checkNow()
                    null
                } catch (problem: MobileException) {
                    problem.message.orEmpty()
                }

            hands.main.execute {
                troubleOfConnecting = trouble
                connections += 1
            }
        }
    }

    fun disconnect() {
        toolpaths.cut()
        hands.keeping.execute(::disconnectOnceStopped)
    }

    fun leave() {
        handOver.close()
        films.drop()
        transfers.leave()
        logs.close()
        forms.dropAll()
        hands.keeping.execute {
            disconnectOnceStopped()
            inOrder.shutdown()
            inOrder.awaitTermination(Long.MAX_VALUE, TimeUnit.NANOSECONDS)
            toolpaths.callOff()
            printer.close()
        }
    }

    fun stop() {
        hands.stopping.execute { printer.emergencyStop() }
        presses.decline()
    }

    fun lookNow() = ask(printer::checkNow)

    fun readTheLights() = ask(printer::readLights)

    fun ask(question: () -> Unit) {
        inOrder.execute(question)
    }

    fun viewToolpaths(path: String) = ask {
        val shown = printer.viewer()
        val isBeingRead = shown.path == path && shown.blank?.reading != null

        if (!isBeingRead) {
            if (shown.path != path) {
                toolpaths.callOff()
            }

            printer.viewFile(path)

            if (printer.viewer().open == null) {
                readTheViewedFile()
            }
        }
    }

    fun loadToolpaths(path: String) = ask {
        toolpaths.callOff()
        printer.viewFile(path)
        readTheViewedFile()
    }

    fun stopReadingToolpaths() = ask(toolpaths::callOff)

    private fun readTheViewedFile() {
        val load = printer.loadViewedFile() ?: return

        toolpaths.start(load) { wanted, goesOn -> fetchToolpaths(pictures, wanted, goesOn) }
    }

    fun <T> answer(question: () -> T, answered: (T) -> Unit) {
        inOrder.execute {
            val answer = question()

            hands.main.execute { answered(answer) }
        }
    }

    fun send(text: String, answered: (Pressed) -> Unit) {
        inOrder.execute {
            val answer = printer.sendTyped(text)

            hands.main.execute { answered(answer) }
        }
    }

    private fun disconnectOnceStopped() {
        hands.stopping.submit {}.get()
        printer.disconnect()
    }

    private fun understood(kept: String): PrinterCredential? =
        try {
            PrinterCredential.fromWhatWasKept(kept)
        } catch (_: MobileException) {
            null
        }

    private fun keepTheTime() = printer.keepTimeOf(changesOf(ZoneId.systemDefault(), Instant.now()))

    private fun showNow() = showing.readWhatIsPressed()

    private fun hear(areas: Set<PrinterArea>) =
        areas.forEach { area ->
            showing.read(area)

            if (area == PrinterArea.QUESTIONS) {
                presses.lookAgain()
            }

            if (area in SEEN_BY_A_TRANSFER) {
                transfers.goOn()
            }

            told(this, area)
        }
}
