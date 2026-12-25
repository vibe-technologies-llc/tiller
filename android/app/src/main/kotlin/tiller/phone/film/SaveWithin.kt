package tiller.phone.film

import java.io.File
import java.io.IOException
import java.io.InputStream

private const val PIECE = 64 * 1024

fun saveWithin(from: InputStream, into: File, length: Long, most: Long, goesOn: (Float?) -> Boolean) {
    if (length > most) {
        throw FilmTrouble.TooLarge(most)
    }

    var written = 0L
    val piece = ByteArray(PIECE)

    into.outputStream().use { to ->
        while (true) {
            val count = from.read(piece)

            if (count < 0) {
                break
            }

            written += count

            if (written > most) {
                throw FilmTrouble.TooLarge(most)
            }

            try {
                to.write(piece, 0, count)
            } catch (_: IOException) {
                throw FilmTrouble.NoRoom()
            }

            if (!goesOn(shareOf(written, length))) {
                throw FilmTrouble.Unwanted()
            }
        }
    }

    if (length >= 0 && written < length) {
        throw FilmTrouble.NotReached()
    }
}

private fun shareOf(written: Long, length: Long) = if (length > 0) (written.toFloat() / length).coerceIn(0f, 1f) else null
