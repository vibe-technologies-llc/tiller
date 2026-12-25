package tiller.phone.file

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.OutputStream
import org.junit.Assert.assertEquals
import org.junit.Test

private const val PATIENCE = 5_000

class DownloadTest {
    private val into = ByteArrayOutputStream()

    private fun take(server: SmallServer, stopper: Stopper = Stopper(), open: () -> OutputStream? = { into }) =
        fetch(requestTo(server.address, null, PATIENCE), open, stopper) {}

    @Test
    fun `a whole file is written where it was asked for`() {
        SmallServer(answerOf("200 OK", "G28\n")).use { server ->
            val answer = take(server) as Answer.Answered

            assertEquals(200, answer.status)
            assertEquals("G28\n", into.toString())
        }
    }

    @Test
    fun `a refusal opens nothing`() {
        SmallServer(answerOf("404 Not Found", """{"error":{"message":"gone"}}""")).use { server ->
            val answer = take(server, open = { error("opened") }) as Answer.Answered

            assertEquals(404, answer.status)
        }
    }

    @Test
    fun `a file cut short is a lost link`() {
        val cut = "HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nG28".toByteArray()

        SmallServer(cut).use { server -> assertEquals(Answer.Lost, take(server)) }
    }

    @Test
    fun `a place that cannot be written is told apart from a broken link`() {
        val full =
            object : OutputStream() {
                override fun write(byte: Int) = throw IOException("full")

                override fun write(bytes: ByteArray, from: Int, length: Int) = throw IOException("full")
            }

        SmallServer(answerOf("200 OK", "G28\n")).use { server ->
            assertEquals(Answer.Unwritable, take(server, open = { full }))
        }
        SmallServer(answerOf("200 OK", "G28\n")).use { server ->
            assertEquals(Answer.Unwritable, take(server, open = { null }))
        }
    }

    @Test
    fun `a provider that throws while the file is written ends the download and not the app`() {
        val refusing =
            object : OutputStream() {
                override fun write(byte: Int) = throw UnsupportedOperationException()

                override fun write(bytes: ByteArray, from: Int, length: Int) = throw IllegalArgumentException()

                override fun close() = throw IllegalStateException()
            }

        SmallServer(answerOf("200 OK", "G28\n")).use { server ->
            assertEquals(Answer.Unwritable, take(server, open = { WrittenIntoAnotherApp(refusing) }))
        }
    }
}
