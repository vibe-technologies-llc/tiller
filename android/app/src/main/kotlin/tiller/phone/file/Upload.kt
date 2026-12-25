package tiller.phone.file

import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.HttpURLConnection
import java.util.UUID

class Form(fields: List<Pair<String, String>>, name: String) {
    private val boundary = "tiller-${UUID.randomUUID().toString().replace("-", "")}"

    val before: ByteArray =
        buildString {
                fields.forEach { (field, value) ->
                    append("--$boundary\r\nContent-Disposition: form-data; name=\"$field\"\r\n\r\n$value\r\n")
                }
                append("--$boundary\r\nContent-Disposition: form-data; name=\"file\"; ")
                append("filename=\"${inAHeader(name)}\"\r\nContent-Type: application/octet-stream\r\n\r\n")
            }
            .toByteArray()

    val after: ByteArray = "\r\n--$boundary--\r\n".toByteArray()

    val contentType = "multipart/form-data; boundary=$boundary"

    fun lengthWith(size: Long): Long = before.size + size + after.size
}

fun post(
    connection: HttpURLConnection,
    form: Form,
    size: Long,
    open: () -> InputStream?,
    stopper: Stopper,
    moved: (Long) -> Unit,
): Answer {
    stopper.holds(connection)

    val source =
        try {
            open() ?: return Answer.Unreadable
        } catch (_: IOException) {
            return Answer.Unreadable
        } catch (_: SecurityException) {
            return Answer.Unreadable
        }

    return try {
        source.use { send(connection, form, size, it, stopper, moved) }
    } finally {
        connection.disconnect()
    }
}

private fun send(
    connection: HttpURLConnection,
    form: Form,
    size: Long,
    source: InputStream,
    stopper: Stopper,
    moved: (Long) -> Unit,
): Answer {
    try {
        connection.requestMethod = "POST"
        connection.doOutput = true
        connection.setRequestProperty("Content-Type", form.contentType)
        connection.setFixedLengthStreamingMode(form.lengthWith(size))

        val wire = connection.outputStream

        wire.write(form.before)

        val cut = copy(source, wire, size, stopper, moved)

        if (cut != null) {
            return cut
        }

        wire.write(form.after)
        wire.close()
    } catch (_: IOException) {
        return if (stopper.isCalledOff) Answer.CalledOff else whatWasAnswered(connection)
    }

    return if (stopper.isCalledOff) Answer.CalledOff else whatWasAnswered(connection)
}

private fun copy(
    source: InputStream,
    wire: OutputStream,
    size: Long,
    stopper: Stopper,
    moved: (Long) -> Unit,
): Answer? {
    val piece = ByteArray(PIECE_OF_A_FILE)
    var sent = 0L

    while (sent < size) {
        if (stopper.isCalledOff) {
            return Answer.CalledOff
        }

        val count =
            try {
                source.read(piece, 0, minOf(piece.size.toLong(), size - sent).toInt())
            } catch (_: IOException) {
                return Answer.Unreadable
            }

        if (count < 0) {
            return Answer.Unreadable
        }

        wire.write(piece, 0, count)
        sent += count
        moved(sent)
    }

    return null
}

private fun whatWasAnswered(connection: HttpURLConnection): Answer =
    try {
        val status = connection.responseCode
        val isGood = status in 200..299

        if (status > 0) {
            Answer.Answered(status, bodyOf(if (isGood) connection.inputStream else connection.errorStream))
        } else {
            Answer.Lost
        }
    } catch (_: IOException) {
        Answer.Lost
    }
