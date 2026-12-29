package tiller.phone.file

import java.io.IOException
import java.io.OutputStream
import java.net.HttpURLConnection
import javax.net.ssl.SSLSocketFactory

data class DownloadOutcome(val answer: Answer, val isLeftBehind: Boolean)

fun carryDownload(
    address: String?,
    sockets: SSLSocketFactory?,
    patienceForAnAnswer: Int,
    headersFor: HeadersFor,
    open: () -> OutputStream?,
    delete: () -> Boolean,
    stopper: Stopper,
    moved: (Long) -> Unit,
): DownloadOutcome {
    val answer =
        if (address == null) {
            Answer.Lost
        } else {
            fetch(requestTo(address, sockets, patienceForAnAnswer, headersFor), open, stopper, moved)
        }
    val isWhole = answer is Answer.Answered && answer.status == HttpURLConnection.HTTP_OK
    val isLeftBehind = !isWhole && !delete()

    return DownloadOutcome(answer, isLeftBehind)
}

fun fetch(connection: HttpURLConnection, open: () -> OutputStream?, stopper: Stopper, moved: (Long) -> Unit): Answer {
    stopper.holds(connection)

    return try {
        receive(connection, open, stopper, moved)
    } catch (_: IOException) {
        if (stopper.isCalledOff) Answer.CalledOff else Answer.Lost
    } finally {
        connection.disconnect()
    }
}

private fun receive(
    connection: HttpURLConnection,
    open: () -> OutputStream?,
    stopper: Stopper,
    moved: (Long) -> Unit,
): Answer {
    val status = connection.responseCode

    if (status != HttpURLConnection.HTTP_OK) {
        return Answer.Answered(status, bodyOf(connection.errorStream))
    }

    val whole = connection.contentLengthLong
    var received = 0L

    val sink =
        try {
            open() ?: return Answer.Unwritable
        } catch (_: IOException) {
            return Answer.Unwritable
        }

    var closeFailed = false

    try {
        connection.inputStream.use { wire ->
            val piece = ByteArray(PIECE_OF_A_FILE)

            while (true) {
                if (stopper.isCalledOff) {
                    return Answer.CalledOff
                }

                val count = wire.read(piece)

                if (count < 0) {
                    break
                }

                try {
                    sink.write(piece, 0, count)
                } catch (_: IOException) {
                    return Answer.Unwritable
                }

                received += count
                moved(received)
            }
        }
    } finally {
        try {
            sink.close()
        } catch (_: IOException) {
            closeFailed = true
        }
    }

    if (closeFailed && !stopper.isCalledOff) {
        return Answer.Unwritable
    }

    return if (whole >= 0 && received != whole) Answer.Lost else Answer.Answered(status, ByteArray(0))
}
