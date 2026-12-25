package tiller.phone.file

import java.io.InputStream

private const val FROM_ANOTHER_APP = "content"

fun inAHeader(name: String): String = name.replace("\"", "%22").replace("\r", "%0D").replace("\n", "%0A")

fun isAllowedFrom(scheme: String?): Boolean = scheme == FROM_ANOTHER_APP

fun sizeOf(declared: Long?, open: () -> InputStream?): Long? = declared?.takeIf { it >= 0 } ?: counted(open)

private fun counted(open: () -> InputStream?): Long? =
    open()?.use { source ->
        val piece = ByteArray(PIECE_OF_A_FILE)
        var total = 0L

        while (true) {
            val count = source.read(piece)

            if (count < 0) {
                break
            }

            total += count
        }

        total
    }
