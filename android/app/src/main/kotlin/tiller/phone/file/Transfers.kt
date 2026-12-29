package tiller.phone.file

import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import javax.net.ssl.SSLSocketFactory
import tiller.phone.picture.socketsThatTrust
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.PrinterHaul
import uniffi.tiller_mobile.PrinterPack
import uniffi.tiller_mobile.PrinterTransferId
import uniffi.tiller_mobile.PrinterTransferTrouble
import uniffi.tiller_mobile.PrinterTransfers
import uniffi.tiller_mobile.ShownQuestion

private const val AN_UPLOAD_IS_ANSWERED_WITHIN = 300_000
private const val A_DOWNLOAD_HEARS_WITHIN = 60_000
private const val BETWEEN_LOOKS_IN_NANOSECONDS = 200_000_000L

private class Source(val uri: Uri, val size: Long)

class Transfers(
    private val boundary: PrinterTransfers,
    private val documents: Documents,
    private val main: Executor,
    authority: String?,
    private val addressToCarry: (String) -> String?,
    private val headersFor: HeadersFor,
) {
    private val carriers = Executors.newCachedThreadPool { work -> Thread(work, "carrying") }
    private val sockets: SSLSocketFactory? by lazy { authority?.let(::socketsThatTrust) }
    private val underWay = ConcurrentHashMap<PrinterTransferId, Stopper>()
    private val sources = mutableMapOf<PrinterTransferId, Source>()
    @Volatile private var isLeft = false

    var shown by mutableStateOf(boundary.shown())
        private set

    var question by mutableStateOf<ShownQuestion?>(null)
        private set

    fun upload(folder: String, uris: List<Uri>) = take(uris) { name, size -> boundary.add(folder, name, size) }

    fun uploadToPrint(uris: List<Uri>) = take(uris, boundary::addToPrint)

    fun answer(isAgreed: Boolean) {
        boundary.answer(isAgreed)
        goOn()
    }

    fun download(file: String, into: Uri) {
        val haul = boundary.download(file)
        val stopper = Stopper()

        underWay[haul.id] = stopper
        carriers.execute { carryDown(haul, into, stopper) }
        readAgain()
    }

    fun downloadArchive(items: List<String>, suggestedName: String, into: Uri) {
        carriers.execute { carryArchive(items, suggestedName, into) }
    }

    fun callOff(id: PrinterTransferId) {
        boundary.callOff(id)
        underWay[id]?.callOff()
        goOn()
    }

    fun stopping(): ShownQuestion? = boundary.stopping()

    fun putAway() {
        boundary.putAway()
        goOn()
    }

    fun goOn() {
        if (isLeft) {
            return
        }

        boundary.goOn()?.let(::send)
        readAgain()
    }

    fun leave() {
        isLeft = true
        underWay.values.forEach(Stopper::callOff)
        carriers.shutdown()
    }

    private fun take(uris: List<Uri>, add: (String, ULong) -> PrinterTransferId) {
        carriers.execute {
            val found = uris.map(documents::describe)

            main.execute {
                if (!isLeft) {
                    found.forEach {
                        val size = it.size

                        if (size == null) {
                            boundary.cannotBeRead(it.name)
                        } else {
                            sources[add(it.name, size.toULong())] = Source(it.uri, size)
                        }
                    }
                    goOn()
                }
            }
        }
    }

    private fun send(haul: PrinterHaul) {
        val source = sources[haul.id] ?: return
        val stopper = Stopper()

        underWay[haul.id] = stopper
        carriers.execute { carryUp(haul, source, stopper) }
    }

    private fun carryUp(haul: PrinterHaul, source: Source, stopper: Stopper) {
        val form = Form(haul.fields.map { it.name to it.value }, haul.name)
        val moved = reporting(haul.id)
        val address = addressToCarry(haul.address)

        val answer =
            if (address == null) {
                Answer.Lost
            } else {
                val connection = requestTo(address, sockets, AN_UPLOAD_IS_ANSWERED_WITHIN, headersFor)

                post(connection, form, source.size, { documents.read(source.uri) }, stopper, moved)
            }

        main.execute { end(haul.id, answer, false) }
    }

    private fun carryArchive(items: List<String>, suggestedName: String, into: Uri) {
        val chosenName = documents.nameOf(into).ifEmpty { suggestedName }

        val packed =
            try {
                boundary.pack(items, chosenName)
            } catch (_: MobileException) {
                documents.delete(into)
                return
            }

        when (packed) {
            is PrinterPack.Refused -> {
                val isLeftBehind = !documents.delete(into)

                main.execute {
                    if (isLeftBehind) {
                        boundary.leftBehind(packed.id)
                    }
                    readAgain()
                }
            }

            is PrinterPack.Ready -> {
                val haul = packed.haul
                val stopper = Stopper()

                underWay[haul.id] = stopper

                if (isLeft) {
                    stopper.callOff()
                    underWay.remove(haul.id)
                    documents.delete(into)
                    return
                }

                main.execute { readAgain() }
                carryDown(haul, into, stopper)
            }
        }
    }

    private fun carryDown(haul: PrinterHaul, into: Uri, stopper: Stopper) {
        var lastMoved = 0L
        val report = reporting(haul.id)
        val moved: (Long) -> Unit = { bytes ->
            lastMoved = bytes
            report(bytes)
        }
        val address = if (haul.needsAToken) addressToCarry(haul.address) else haul.address

        val outcome =
            carryDownload(
                address,
                sockets,
                A_DOWNLOAD_HEARS_WITHIN,
                headersFor,
                { documents.write(into) },
                { documents.delete(into) },
                stopper,
                moved,
            )

        main.execute {
            if (lastMoved > 0L) {
                boundary.hasMoved(haul.id, lastMoved.toULong())
            }
            end(haul.id, outcome.answer, outcome.isLeftBehind)
        }
    }

    private fun reporting(id: PrinterTransferId): (Long) -> Unit {
        var lastLook = 0L

        return { moved ->
            val now = System.nanoTime()

            if (now - lastLook > BETWEEN_LOOKS_IN_NANOSECONDS) {
                lastLook = now
                main.execute {
                    boundary.hasMoved(id, moved.toULong())
                    readAgain()
                }
            }
        }
    }

    private fun end(id: PrinterTransferId, answer: Answer, isLeftBehind: Boolean) {
        underWay.remove(id)
        sources.remove(id)

        when (answer) {
            is Answer.Answered -> boundary.answered(id, answer.status.toUShort(), answer.body, isLeftBehind)
            Answer.Lost -> boundary.gaveUp(id, PrinterTransferTrouble.LOST, isLeftBehind)
            Answer.Unreadable -> boundary.gaveUp(id, PrinterTransferTrouble.UNREADABLE, isLeftBehind)
            Answer.Unwritable -> boundary.gaveUp(id, PrinterTransferTrouble.UNWRITABLE, isLeftBehind)
            Answer.CalledOff ->
                if (isLeftBehind) {
                    boundary.leftBehind(id)
                }
        }

        goOn()
    }

    fun readAgain() {
        shown = boundary.shown()
        question = boundary.question()
    }
}
