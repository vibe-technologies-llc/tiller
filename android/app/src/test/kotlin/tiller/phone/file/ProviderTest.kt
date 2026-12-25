package tiller.phone.file

import java.io.ByteArrayInputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

private val THROWN_BY_A_PROVIDER =
    listOf(
        IllegalArgumentException(),
        NullPointerException(),
        IllegalStateException(),
        UnsupportedOperationException(),
        SecurityException(),
    )

private class Failing(private val problem: RuntimeException) : InputStream() {
    override fun read(): Int = throw problem

    override fun read(piece: ByteArray, offset: Int, length: Int): Int = throw problem

    override fun close() = throw problem
}

private class Refusing(private val problem: RuntimeException) : OutputStream() {
    override fun write(byte: Int) = throw problem

    override fun close() = throw problem
}

class ProviderTest {
    @Test
    fun `what a provider throws while asked is a failure to read or write`() {
        THROWN_BY_A_PROVIDER.forEach { thrown ->
            val failure = assertThrows(IOException::class.java) { fromAnotherApp { throw thrown } }

            assertEquals(thrown, failure.cause)
        }
    }

    @Test
    fun `what a provider throws from its streams is the same failure`() {
        THROWN_BY_A_PROVIDER.forEach { thrown ->
            val source = ReadFromAnotherApp(Failing(thrown))
            val sink = WrittenIntoAnotherApp(Refusing(thrown))

            assertThrows(IOException::class.java) { source.read(ByteArray(8)) }
            assertThrows(IOException::class.java) { source.read() }
            assertThrows(IOException::class.java) { sink.write(ByteArray(8)) }

            source.close()
            sink.close()
        }
    }

    @Test
    fun `a file whose length cannot be counted says so`() {
        val source = { ReadFromAnotherApp(Failing(IllegalStateException())) }

        assertThrows(IOException::class.java) { sizeOf(null, source) }
        assertEquals(3L, sizeOf(null) { ReadFromAnotherApp(ByteArrayInputStream(ByteArray(3))) })
    }

    @Test
    fun `a sink that fails only when closed has not been written`() {
        val sink =
            WrittenIntoAnotherApp(
                object : OutputStream() {
                    override fun write(byte: Int) {}

                    override fun close() = throw IllegalStateException()
                }
            )

        assertThrows(IOException::class.java) { sink.close() }
    }
}
