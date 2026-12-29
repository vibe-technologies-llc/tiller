package tiller.phone.picture

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLSocketFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import tiller.phone.file.HeadersFor
import tiller.phone.file.carry
import uniffi.tiller_mobile.ShownAddress
import uniffi.tiller_mobile.pictureLimits

private const val PATIENCE_IN_MILLISECONDS = 12_000
private const val PIECE = 16 * 1024
private const val PICTURES_KEPT = 48

class Pictures(
    private val urlOf: (ShownAddress) -> String,
    private val urlForPicture: (ShownAddress) -> String?,
    private val authority: String?,
    private val headersFor: HeadersFor,
) {
    private val limits by lazy(::pictureLimits)
    private val kept = LruCache<String, Bitmap>(PICTURES_KEPT)
    private val sockets: SSLSocketFactory? by lazy { authority?.let(::socketsThatTrust) }

    fun alreadyHere(path: String): Bitmap? = kept.get(path)

    suspend fun atThePrinter(path: String): Bitmap? =
        kept.get(path) ?: fetch(ShownAddress(path, isAtThePrinter = true))?.also { kept.put(path, it) }

    suspend fun fetch(place: ShownAddress): Bitmap? =
        withContext(Dispatchers.IO) {
            try {
                bytesFrom(place)?.let(::decode)
            } catch (_: IOException) {
                null
            }
        }

    fun <T> open(place: ShownAddress, read: (HttpURLConnection) -> T): T? {
        val address = (if (place.isAtThePrinter) urlForPicture(place) else urlOf(place)) ?: return null
        val connection = URL(address).openConnection() as HttpURLConnection

        if (connection is HttpsURLConnection && place.isAtThePrinter) {
            sockets?.let { connection.sslSocketFactory = it }
        }

        connection.connectTimeout = PATIENCE_IN_MILLISECONDS
        connection.readTimeout = PATIENCE_IN_MILLISECONDS
        connection.instanceFollowRedirects = false
        connection.useCaches = false
        connection.carry(headersFor(address))

        return try {
            read(connection)
        } finally {
            connection.disconnect()
        }
    }

    private fun bytesFrom(place: ShownAddress): ByteArray? =
        open(place) { connection ->
            if (connection.responseCode == HttpURLConnection.HTTP_OK) {
                connection.inputStream.use(::readWithinTheLimit)
            } else {
                null
            }
        }

    private fun readWithinTheLimit(stream: InputStream): ByteArray? {
        val read = ByteArrayOutputStream()
        val piece = ByteArray(PIECE)

        while (true) {
            val count = stream.read(piece)

            when {
                count < 0 -> return read.toByteArray()
                read.size() + count > limits.bytes.toInt() -> return null
                else -> read.write(piece, 0, count)
            }
        }
    }

    private fun decode(bytes: ByteArray): Bitmap? {
        val measured = BitmapFactory.Options().apply { inJustDecodeBounds = true }

        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, measured)

        val longest = limits.longestSide.toInt()
        val isFit = measured.outWidth in 1..longest && measured.outHeight in 1..longest

        return if (isFit) BitmapFactory.decodeByteArray(bytes, 0, bytes.size) else null
    }
}
