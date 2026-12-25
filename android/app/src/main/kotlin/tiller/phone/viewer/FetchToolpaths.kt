package tiller.phone.viewer

import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import tiller.phone.picture.Pictures
import uniffi.tiller_mobile.ShownAddress
import uniffi.tiller_mobile.ViewerLoadInterface

private const val PIECE = 64 * 1024
private const val LONGEST_REFUSAL = 4 * 1024

fun fetchToolpaths(pictures: Pictures, load: ViewerLoadInterface, goesOn: () -> Boolean) {
    try {
        val opened = pictures.open(ShownAddress(load.address(), isAtThePrinter = true)) { connection ->
            val status = connection.responseCode

            if (status == HttpURLConnection.HTTP_OK) {
                connection.inputStream.use { feed(it, connection.contentLengthLong, load, goesOn) }
            } else {
                load.wasRefused(status.toUShort(), refusalOf(connection))
            }
        }

        if (opened == null && goesOn()) {
            load.wasCut()
        }
    } catch (_: IOException) {
        if (goesOn()) {
            load.wasCut()
        }
    }
}

fun feed(from: InputStream, length: Long, load: ViewerLoadInterface, goesOn: () -> Boolean) {
    val piece = ByteArray(PIECE)
    var read = 0L

    while (goesOn()) {
        val count = from.read(piece)

        if (count < 0) {
            if (length >= 0 && read < length) {
                load.wasCut()
            } else {
                load.hasReadAll()
            }

            return
        }

        read += count
        load.read(piece.copyOf(count))
    }
}

private fun refusalOf(connection: HttpURLConnection): ByteArray =
    connection.errorStream?.use { stream ->
        val body = ByteArray(LONGEST_REFUSAL)
        var read = 0

        while (read < body.size) {
            val count = stream.read(body, read, body.size - read)

            if (count < 0) {
                break
            }

            read += count
        }

        body.copyOf(read)
    } ?: ByteArray(0)
