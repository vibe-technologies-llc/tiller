package tiller.phone.file

import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLSocketFactory
import uniffi.tiller_mobile.PrinterHeader

private const val PATIENCE_TO_CONNECT = 12_000
private const val LARGEST_ANSWER = 64 * 1024
const val PIECE_OF_A_FILE = 64 * 1024

typealias HeadersFor = (String) -> List<PrinterHeader>

fun HttpURLConnection.carry(headers: List<PrinterHeader>) =
    headers.forEach { setRequestProperty(it.name, it.value) }

sealed interface Answer {
    class Answered(val status: Int, val body: ByteArray) : Answer

    data object Lost : Answer

    data object Unreadable : Answer

    data object Unwritable : Answer

    data object CalledOff : Answer
}

fun requestTo(
    address: String,
    sockets: SSLSocketFactory?,
    patienceForAnAnswer: Int,
    headersFor: HeadersFor,
): HttpURLConnection {
    val connection = URL(address).openConnection() as HttpURLConnection

    if (connection is HttpsURLConnection) {
        sockets?.let { connection.sslSocketFactory = it }
    }

    connection.connectTimeout = PATIENCE_TO_CONNECT
    connection.readTimeout = patienceForAnAnswer
    connection.instanceFollowRedirects = false
    connection.useCaches = false
    connection.carry(headersFor(address))

    return connection
}

fun bodyOf(stream: InputStream?): ByteArray {
    val read = ByteArrayOutputStream()
    val piece = ByteArray(PIECE_OF_A_FILE)

    stream?.use {
        while (read.size() < LARGEST_ANSWER) {
            val count = it.read(piece, 0, minOf(piece.size, LARGEST_ANSWER - read.size()))

            if (count < 0) {
                break
            }

            read.write(piece, 0, count)
        }
    }

    return read.toByteArray()
}
