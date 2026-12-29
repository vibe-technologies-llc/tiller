package tiller.phone.file

import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream
import kotlin.concurrent.thread
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val PATIENCE = 5_000

class DownloadTest {
    private val into = ByteArrayOutputStream()

    private fun take(server: SmallServer, stopper: Stopper = Stopper(), open: () -> OutputStream? = { into }) =
        fetch(requestTo(server.address, null, PATIENCE) { emptyList() }, open, stopper) {}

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

    @Test
    fun `a whole chunked archive is written whole`() {
        val folder = Files.createTempDirectory("archive-whole").toFile()
        val file = File(folder, "collection.zip")
        val zipBytes = zipped("gcodes/cube.gcode" to "G28\n", "gcodes/boat.gcode" to "G28 Z\n")
        val reply = chunkedReply(zipBytes.copyOfRange(0, zipBytes.size / 2), zipBytes.copyOfRange(zipBytes.size / 2, zipBytes.size), finish = true)

        try {
            SmallServer(reply).use { server ->
                val outcome =
                    carryDownload(
                        server.address,
                        null,
                        PATIENCE,
                        { emptyList() },
                        { file.outputStream() },
                        { file.delete() },
                        Stopper(),
                    ) {}

                val answer = outcome.answer as Answer.Answered

                assertEquals(200, answer.status)
                assertFalse(outcome.isLeftBehind)
                assertTrue(file.exists())
                assertEquals(
                    mapOf("gcodes/cube.gcode" to "G28\n", "gcodes/boat.gcode" to "G28 Z\n"),
                    unzipped(file),
                )
            }
        } finally {
            folder.deleteRecursively()
        }
    }

    @Test
    fun `an archive that breaks off half-way leaves no file and says so`() {
        val folder = Files.createTempDirectory("archive-broken").toFile()
        val file = File(folder, "broken.zip")
        val reply = chunkedReply("PK\u0003\u0004partial".toByteArray(), finish = false)

        try {
            SmallServer(reply).use { server ->
                val outcome =
                    carryDownload(
                        server.address,
                        null,
                        PATIENCE,
                        { emptyList() },
                        { file.outputStream() },
                        { file.delete() },
                        Stopper(),
                    ) {}

                assertEquals(Answer.Lost, outcome.answer)
                assertFalse(outcome.isLeftBehind)
                assertFalse(file.exists())
            }
        } finally {
            folder.deleteRecursively()
        }
    }

    @Test
    fun `an archive called off leaves no file`() {
        val folder = Files.createTempDirectory("archive-stopped").toFile()
        val file = File(folder, "stopped.zip")
        val stopper = Stopper()
        val release = CountDownLatch(1)

        try {
            ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { socket ->
                val address = "http://127.0.0.1:${socket.localPort}/server/files/pack/tok"

                thread {
                    socket.accept().use { client ->
                        val head = StringBuilder()
                        val wire = client.getInputStream()

                        while (!head.endsWith("\r\n\r\n")) {
                            head.append(wire.read().toChar())
                        }

                        client.getOutputStream().apply {
                            write(chunkedReply("PK\u0003\u0004first".toByteArray(), finish = false))
                            flush()
                        }
                        release.await(10, TimeUnit.SECONDS)
                    }
                }

                val outcome =
                    carryDownload(
                        address,
                        null,
                        PATIENCE,
                        { emptyList() },
                        { file.outputStream() },
                        { file.delete() },
                        stopper,
                    ) {
                        stopper.callOff()
                        release.countDown()
                    }

                assertEquals(Answer.CalledOff, outcome.answer)
                assertFalse(outcome.isLeftBehind)
                assertFalse(file.exists())
            }
        } finally {
            release.countDown()
            folder.deleteRecursively()
        }
    }
}

private fun chunkedReply(vararg pieces: ByteArray, finish: Boolean): ByteArray {
    val out = ByteArrayOutputStream()

    out.write("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".toByteArray())
    for (piece in pieces) {
        out.write("${piece.size.toString(16)}\r\n".toByteArray())
        out.write(piece)
        out.write("\r\n".toByteArray())
    }
    if (finish) {
        out.write("0\r\n\r\n".toByteArray())
    }

    return out.toByteArray()
}

private fun zipped(vararg entries: Pair<String, String>): ByteArray {
    val out = ByteArrayOutputStream()

    ZipOutputStream(out).use { zip ->
        for ((name, text) in entries) {
            zip.putNextEntry(ZipEntry(name))
            zip.write(text.toByteArray())
            zip.closeEntry()
        }
    }

    return out.toByteArray()
}

private fun unzipped(file: File): Map<String, String> {
    val entries = mutableMapOf<String, String>()

    ZipInputStream(file.inputStream()).use { zip ->
        while (true) {
            val entry = zip.nextEntry ?: break

            entries[entry.name] = zip.readBytes().toString(Charsets.UTF_8)
        }
    }

    return entries
}
