package tiller.phone

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.util.UUID
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import tiller.phone.file.Documents
import tiller.phone.film.FilmReel
import tiller.phone.printer.Hands
import tiller.phone.printer.Line
import tiller.phone.store.Kept
import tiller.phone.store.PrinterStore
import tiller.phone.store.SavedPrinter
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.PrinterArea
import uniffi.tiller_mobile.PrinterLook
import uniffi.tiller_mobile.ShownQuestion

private const val PRINTERS = "printers.json"
private const val FILMS = "films"
private const val G_CODES = "gcodes"

private fun oneThread(name: String) = Executors.newSingleThreadExecutor { work -> Thread(work, name) }

data class Arrived(val files: List<Uri>, val isForPrinting: Boolean)

class Stopping(val question: ShownQuestion, val then: () -> Unit)

class Desk(context: Context, main: Executor) {
    private val hands = Hands(main)
    private val store = PrinterStore(File(context.filesDir, PRINTERS))
    private val films = FilmReel(File(context.cacheDir, FILMS), oneThread("films"), main)
    private val documents = Documents(context.applicationContext.contentResolver)
    private var isInFront = false

    var kept by mutableStateOf(Kept())
        private set

    var cannotBeRead by mutableStateOf(false)
        private set

    var isNotSaved by mutableStateOf(false)
        private set

    var line by mutableStateOf<Line?>(null)
        private set

    var troubleOfOpening by mutableStateOf<String?>(null)
        private set

    var lookChanged by mutableIntStateOf(0)
        private set

    var arrived by mutableStateOf<Arrived?>(null)
        private set

    var isAtTheFiles by mutableStateOf(false)
        private set

    var stopping by mutableStateOf<Stopping?>(null)
        private set

    val look: PrinterLook

    init {
        val read = store.read()

        kept = read ?: Kept()
        cannotBeRead = read == null
        look = PrinterLook.fromWhatWasKept(kept.look)
        openTheKeptOne()
    }

    fun comesToTheFront() {
        isInFront = true
        line?.connect()
    }

    fun isGoneToTheBack() {
        isInFront = false
        line?.disconnect()
    }

    fun arrive(files: Arrived) {
        arrived = files
    }

    fun turnAway() {
        arrived = null
    }

    fun sendWhatArrivedTo(printer: SavedPrinter) {
        if (line?.saved?.id == printer.id) {
            sendWhatArrived()
        } else {
            unlessItStopsTransfers {
                switchTo(printer)
                sendWhatArrived()
            }
        }
    }

    fun hasShownTheFiles() {
        isAtTheFiles = false
    }

    fun answerStopping(isAgreed: Boolean) {
        val asked = stopping ?: return

        stopping = null

        if (isAgreed) {
            asked.then()
        }
    }

    fun open(printer: SavedPrinter) {
        if (line?.saved?.id != printer.id) {
            unlessItStopsTransfers { switchTo(printer) }
        }
    }

    fun add(name: String, address: String, authority: String?) {
        val printer = SavedPrinter(UUID.randomUUID().toString(), name, address, authority = authority)

        keep(kept.copy(printers = kept.printers + printer))
        unlessItStopsTransfers { switchTo(printer) }
    }

    fun change(printer: SavedPrinter) {
        val keepIt = { keep(kept.copy(printers = kept.printers.map { if (it.id == printer.id) printer else it })) }

        if (line?.saved?.id == printer.id) {
            unlessItStopsTransfers {
                keepIt()
                openTheKeptOne()
            }
        } else {
            keepIt()
        }
    }

    fun remove(printer: SavedPrinter) {
        val removeIt = {
            val left = kept.printers.filter { it.id != printer.id }
            val isOpen = kept.open == printer.id

            keep(kept.copy(printers = left, open = if (isOpen) left.firstOrNull()?.id else kept.open))

            if (isOpen) {
                openTheKeptOne()
            }
        }

        if (line?.saved?.id == printer.id) {
            unlessItStopsTransfers(removeIt)
        } else {
            removeIt()
        }
    }

    private fun sendWhatArrived() {
        val files = arrived ?: return
        val line = line ?: return

        arrived = null
        isAtTheFiles = true

        if (files.isForPrinting) {
            line.transfers.uploadToPrint(files.files)
        } else {
            line.transfers.upload(G_CODES, files.files)
        }
    }

    private fun switchTo(printer: SavedPrinter) {
        keep(kept.copy(open = printer.id))
        openTheKeptOne()
    }

    private fun unlessItStopsTransfers(act: () -> Unit) {
        val question = line?.transfers?.stopping()

        if (question == null) {
            act()
        } else {
            stopping = Stopping(question, act)
        }
    }

    fun startANewList() {
        hands.keeping.execute {
            val isAside = store.putAsideWhatCannotBeRead()

            hands.main.execute {
                cannotBeRead = !isAside
                keep(kept)
            }
        }
    }

    fun choose(look: Int, isDarkAround: Boolean) {
        this.look.choose(look.toUInt(), isDarkAround)
        keepTheLook()
    }

    fun pickATheme(line: Line, id: String) {
        line.answer({ look.pick(line.printer, id) }) { keepTheLook() }
    }

    private fun openTheKeptOne() {
        line?.leave()
        line = null
        troubleOfOpening = null

        val printer = kept.printers.find { it.id == kept.open } ?: return

        try {
            line = Line(printer, hands, films, documents, ::hear)
        } catch (problem: MobileException) {
            troubleOfOpening = problem.message
        }

        if (isInFront) {
            line?.connect()
        }
    }

    private fun hear(line: Line, area: PrinterArea) {
        when (area) {
            PrinterArea.LIKENESS -> keepTheLikeness(line)
            PrinterArea.SETTINGS -> if (look.follow(line.printer)) keepTheLook()
            else -> Unit
        }
    }

    private fun keepTheLikeness(line: Line) {
        val likeness = line.printer.likeness() ?: return
        val printers = kept.printers.map { if (it.id == line.saved.id) it.copy(likeness = likeness) else it }

        if (printers != kept.printers) {
            keep(kept.copy(printers = printers))
        }
    }

    private fun keepTheLook() {
        lookChanged += 1
        keep(kept.copy(look = look.toBeKept()))
    }

    private fun keep(changed: Kept) {
        kept = changed
        hands.keeping.execute {
            val isSaved = store.write(changed)

            hands.main.execute { isNotSaved = !isSaved }
        }
    }
}
