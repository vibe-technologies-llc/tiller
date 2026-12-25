package tiller.phone.film

import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import tiller.phone.picture.Pictures
import uniffi.tiller_mobile.ShownAddress

private const val LARGEST_FILM = 512L * 1024 * 1024

fun fetchFilm(pictures: Pictures, address: String, into: File, goesOn: (Float?) -> Boolean) {
    try {
        pictures.open(ShownAddress(address, isAtThePrinter = true)) { connection ->
            val status = connection.responseCode

            if (status != HttpURLConnection.HTTP_OK) {
                throw FilmTrouble.NotGiven(status)
            }

            connection.inputStream.use { saveWithin(it, into, connection.contentLengthLong, LARGEST_FILM, goesOn) }
        } ?: throw FilmTrouble.NotReached()
    } catch (_: IOException) {
        throw FilmTrouble.NotReached()
    }
}
