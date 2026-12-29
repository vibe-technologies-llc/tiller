package tiller.phone

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.net.toUri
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
import tiller.phone.printer.CloudflareEntry
import tiller.phone.printer.Errand
import tiller.phone.printer.ErrandListener
import tiller.phone.printer.Hands
import tiller.phone.printer.Line
import tiller.phone.printer.PassKeeper
import tiller.phone.printer.networkNewsOf
import tiller.phone.store.CredentialStore
import tiller.phone.store.Kept
import tiller.phone.store.PrinterStore
import tiller.phone.store.SavedPrinter
import tiller.phone.store.stillHas
import tiller.phone.store.stillLeadsOutside
import uniffi.tiller_mobile.CloudflareSignInListener
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.PrinterArea
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterCloudflareSignIn
import uniffi.tiller_mobile.PrinterLook
import uniffi.tiller_mobile.PrinterPass
import uniffi.tiller_mobile.ShownQuestion
import uniffi.tiller_mobile.ShownJob
import uniffi.tiller_mobile.cloudflareSignInWords
import uniffi.tiller_mobile.keptSignInWords
import uniffi.tiller_mobile.readAwayAddress

private const val PRINTERS = "printers.json"
private const val FILMS = "films"
private const val LOGS = "logs"
private const val G_CODES = "gcodes"

private fun oneThread(name: String) = Executors.newSingleThreadExecutor { work -> Thread(work, name) }

data class Arrived(val files: List<Uri>, val isForPrinting: Boolean)

class Stopping(val question: ShownQuestion, val then: () -> Unit)

class Desk(context: Context, main: Executor) {
    private val appContext = context.applicationContext
    private val hands = Hands(main)
    private val store = PrinterStore(File(context.filesDir, PRINTERS))
    private val films = FilmReel(File(context.cacheDir, FILMS), oneThread("films"), main)
    private val logs = File(context.cacheDir, LOGS)
    private val documents = Documents(context.applicationContext.contentResolver)
    private val credentials = CredentialStore(context)
    private val signInWords = keptSignInWords()
    private val cloudflareWords = cloudflareSignInWords()
    private val passes =
        PassKeeper(
            credentials::writePass,
            hands.keeping,
            hands.main,
            signInWords.notKept,
            cloudflareWords.notDeleted,
        ) { id, words ->
            line?.takeIf { it.saved.id == id }?.troubleOfPass = words
        }
    private val news = networkNewsOf(appContext)
    private var openingGeneration = 0
    private var sendsOnceOpenTo: String? = null
    private var isInFront = false
    private var printServiceRequested = false
    private var printServiceListener: ((ShownJob?) -> Unit)? = null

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

    var isOpening by mutableStateOf(false)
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

    val entry =
        CloudflareEntry(
            ::startTheErrand,
            ::browse,
            main,
            context.getString(R.string.no_browser),
            context.getString(R.string.sign_in_interrupted),
            ::keepTheSignIn,
        )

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
        line?.let(::updatePrintService)

        if (!printServiceRequested) {
            line?.disconnect()
        }
    }

    fun attachPrintService(listener: (ShownJob?) -> Unit) {
        printServiceRequested = true
        printServiceListener = listener
        line?.connect()
        line?.let { listener(currentPrint(it)) }
    }

    fun detachPrintService() {
        printServiceRequested = false
        printServiceListener = null

        if (!isInFront) {
            line?.disconnect()
        }
    }

    fun pressFromNotification(action: PrinterAction) {
        line?.presses?.press(action)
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
                sendsOnceOpenTo = printer.id
                switchTo(printer)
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

    fun add(name: String, address: String, away: String?, authority: String?) {
        val printer = SavedPrinter(UUID.randomUUID().toString(), name, address, authority = authority, away = away)

        keep(kept.copy(printers = kept.printers + printer))
        unlessItStopsTransfers { switchTo(printer) }
    }

    fun change(printer: SavedPrinter) {
        val before = kept.printers.firstOrNull { it.id == printer.id }
        val keepIt = {
            if (before != null && before.address != printer.address) {
                forgetCredential(printer.id)
            }

            if (before != null && before.away != printer.away) {
                passes.forget(printer.id)
            }

            keep(kept.copy(printers = kept.printers.map { if (it.id == printer.id) printer else it }))
        }

        if (kept.open == printer.id) {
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
            forgetAllSecrets(printer.id)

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

    fun signInAtCloudflare() {
        line?.let { open -> kept.printers.firstOrNull { it.id == open.saved.id } }?.let(entry::begin)
    }

    fun signOutOfCloudflare() {
        val open = line ?: return

        passes.signOut(open.saved.id) { open.ask { open.printer.takePass(null) } }
    }

    fun signInWasInterrupted(id: String) {
        if (entry.current == null) {
            kept.printers.firstOrNull { it.id == id && it.id == kept.open }?.let(entry::wasInterrupted)
        }
    }

    fun takeTheOtherWay(printer: SavedPrinter, offered: String) {
        val away =
            try {
                readAwayAddress(offered)
            } catch (_: MobileException) {
                return
            }

        kept.printers.firstOrNull { it.id == printer.id }?.let { change(it.copy(away = away)) }
    }

    fun declineTheOtherWay(printer: SavedPrinter, offered: String) {
        val printers = kept.printers.map { if (it.id == printer.id) it.copy(declinedAway = offered) else it }

        keep(kept.copy(printers = printers))
    }

    private fun startTheErrand(away: String, told: ErrandListener<PrinterPass>): Errand {
        val signIn =
            PrinterCloudflareSignIn.start(
                away,
                "${appContext.packageName}://signed-in",
                object : CloudflareSignInListener {
                    override fun openPage(url: String) = told.openPage(url)

                    override fun signedIn(pass: PrinterPass) = told.signedIn(pass)

                    override fun failed(reason: String) = told.failed(reason)
                },
            )

        return object : Errand {
            override fun answer(link: String): String? =
                try {
                    signIn.answer(link)
                    null
                } catch (problem: MobileException) {
                    problem.message.orEmpty()
                }

            override fun cancel() {
                signIn.cancel()
                signIn.close()
            }
        }
    }

    private fun browse(page: String): Boolean {
        val intent =
            Intent(Intent.ACTION_VIEW, page.toUri())
                .addCategory(Intent.CATEGORY_BROWSABLE)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

        return try {
            appContext.startActivity(intent)
            true
        } catch (_: ActivityNotFoundException) {
            false
        }
    }

    private fun keepTheSignIn(printer: SavedPrinter, pass: PrinterPass) {
        val now = kept.printers.firstOrNull { it.id == printer.id } ?: return

        if (now.address != printer.address || now.away != printer.away) {
            return
        }

        val text = pass.toBeKept() ?: return

        if (now.away == null) {
            keep(kept.copy(printers = kept.printers.map { if (it.id == now.id) now.copy(away = now.address) else it }))
            passes.signedIn(now.id, text)

            if (kept.open == now.id) {
                unlessItStopsTransfers(::openTheKeptOne)
            }
        } else {
            passes.signedIn(now.id, text)
            line?.takeIf { it.saved.id == now.id }?.printer?.takePass(pass)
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
        if (printServiceRequested) {
            printServiceRequested = false
            printServiceListener = null
            appContext.stopService(PrintService.intent(appContext))
        }

        if (entry.current?.printer?.id != kept.open) {
            entry.cancel()
        }

        line?.let(::keepWhatItHolds)
        line?.leave()
        line = null
        troubleOfOpening = null

        val generation = ++openingGeneration
        val printer = kept.printers.find { it.id == kept.open }

        isOpening = printer != null

        if (sendsOnceOpenTo != kept.open) {
            sendsOnceOpenTo = null
        }

        if (printer == null) {
            return
        }

        hands.keeping.execute {
            val read = credentials.read(printer.id)

            if (read.wasUnreadable) {
                credentials.forget(printer.id)
            }

            hands.main.execute {
                if (generation == openingGeneration) {
                    openWith(printer, read)
                }
            }
        }
    }

    private fun openWith(printer: SavedPrinter, read: CredentialStore.ReadResult) {
        isOpening = false

        try {
            val opened = Line(printer, hands, films, documents, logs, news, ::hear, read.credential, read.pass)

            passes.opened(printer.id)

            if (opened.keptCredentialWasRejected) {
                forgetCredential(printer.id)
            }

            if (opened.keptPassWasRejected) {
                passes.rejected(printer.id)
            }

            if (read.wasUnreadable || opened.keptCredentialWasRejected) {
                opened.troubleOfSignIn = signInWords.unreadable
            }

            line = opened
        } catch (problem: MobileException) {
            troubleOfOpening = problem.message
        }

        if (isInFront || printServiceRequested) {
            line?.connect()
        }

        if (sendsOnceOpenTo == printer.id) {
            sendsOnceOpenTo = null
            sendWhatArrived()
        }
    }

    private fun hear(line: Line, area: PrinterArea) {
        when (area) {
            PrinterArea.LIKENESS -> keepTheLikeness(line)
            PrinterArea.CREDENTIAL -> keepCredential(line)
            PrinterArea.PASS -> keepPassOf(line)
            PrinterArea.SETTINGS -> if (look.follow(line.printer)) keepTheLook()
            else -> Unit
        }

        updatePrintService(line)
    }

    private fun currentPrint(): ShownJob? = line?.let(::currentPrint)

    private fun currentPrint(line: Line): ShownJob? = line.showing.job.job?.takeIf(ShownJob::isUnderWay)

    private fun updatePrintService(line: Line) {
        val print = currentPrint(line)

        if (print != null) {
            if (!printServiceRequested) {
                printServiceRequested = true
                appContext.startForegroundService(PrintService.intent(appContext))
            }

            printServiceListener?.invoke(print)
        } else if (printServiceRequested) {
            printServiceListener?.invoke(null)
            printServiceRequested = false
            appContext.stopService(PrintService.intent(appContext))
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

    private fun keepWhatItHolds(line: Line) {
        if (line.printer.credentialToBeKept() != null) {
            keepCredential(line)
        }

        if (line.printer.passToBeKept() != null) {
            keepPassOf(line)
        }
    }

    private fun keepPassOf(line: Line) {
        if (kept.stillLeadsOutside(line.saved)) {
            passes.fromConnection(line.saved.id, line.printer.passToBeKept())
        }
    }

    private fun keepCredential(line: Line) {
        if (!kept.stillHas(line.saved)) {
            return
        }

        val credential = line.printer.credentialToBeKept()

        hands.keeping.execute {
            val isKept = credentials.write(line.saved.id, credential)

            hands.main.execute {
                if (!isKept) {
                    line.troubleOfSignIn = signInWords.notKept
                } else if (credential != null) {
                    line.troubleOfSignIn = null
                }
            }
        }
    }

    private fun forgetCredential(id: String) {
        hands.keeping.execute { credentials.write(id, null) }
    }

    private fun forgetAllSecrets(id: String) {
        hands.keeping.execute { credentials.forget(id) }
    }

    private fun keep(changed: Kept) {
        kept = changed
        hands.keeping.execute {
            val isSaved = store.write(changed)

            hands.main.execute { isNotSaved = !isSaved }
        }
    }
}
