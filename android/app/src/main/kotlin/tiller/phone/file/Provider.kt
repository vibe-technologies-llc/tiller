package tiller.phone.file

import java.io.FilterInputStream
import java.io.FilterOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

fun <T> fromAnotherApp(ask: () -> T): T =
    try {
        ask()
    } catch (problem: RuntimeException) {
        throw IOException(problem)
    }

class ReadFromAnotherApp(source: InputStream) : FilterInputStream(source) {
    override fun read(): Int = fromAnotherApp { super.read() }

    override fun read(piece: ByteArray, offset: Int, length: Int): Int =
        fromAnotherApp { super.read(piece, offset, length) }

    override fun close() {
        try {
            fromAnotherApp { super.close() }
        } catch (_: IOException) {}
    }
}

class WrittenIntoAnotherApp(sink: OutputStream) : FilterOutputStream(sink) {
    private var hasFailed = false

    override fun write(byte: Int) = remembering { out.write(byte) }

    override fun write(piece: ByteArray, offset: Int, length: Int) = remembering { out.write(piece, offset, length) }

    override fun flush() = remembering { out.flush() }

    override fun close() {
        try {
            fromAnotherApp { out.close() }
        } catch (problem: IOException) {
            if (!hasFailed) {
                throw problem
            }
        }
    }

    private fun remembering(act: () -> Unit) {
        try {
            fromAnotherApp(act)
        } catch (problem: IOException) {
            hasFailed = true
            throw problem
        }
    }
}
