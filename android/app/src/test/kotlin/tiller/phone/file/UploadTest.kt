package tiller.phone.file

import java.io.ByteArrayInputStream
import java.io.IOException
import java.io.InputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val PATIENCE = 5_000

class UploadTest {
    private val file = ByteArray(200_000) { (it % 251).toByte() }
    private val form = Form(listOf("root" to "gcodes", "path" to "parts"), "a \"boat\" ł.gcode")

    private fun send(server: SmallServer, size: Long, stopper: Stopper = Stopper(), open: () -> InputStream?) =
        post(requestTo(server.address, null, PATIENCE) { emptyList() }, form, size, open, stopper) {}

    @Test
    fun `the fields come before the file and the file arrives byte for byte`() {
        SmallServer(answerOf("201 Created", "{}")).use { server ->
            val answer = send(server, file.size.toLong()) { ByteArrayInputStream(file) }
            val heard = server.heard()
            val text = String(heard.body, Charsets.ISO_8859_1)

            assertTrue(heard.head.startsWith("POST /server/files/upload HTTP/1.1"))
            assertTrue(heard.head.contains("multipart/form-data; boundary=tiller-"))
            assertEquals(form.lengthWith(file.size.toLong()).toInt(), heard.body.size)
            assertTrue(text.indexOf("name=\"root\"\r\n\r\ngcodes") < text.indexOf("name=\"path\"\r\n\r\nparts"))
            assertTrue(text.indexOf("name=\"path\"") < text.indexOf("name=\"file\""))
            assertTrue(String(heard.body).contains("filename=\"a %22boat%22 ł.gcode\""))
            assertArrayEquals(file, heard.body.copyOfRange(form.before.size, form.before.size + file.size))
            assertEquals(201, (answer as Answer.Answered).status)
        }
    }

    @Test
    fun `a refusal comes back with the words of the server`() {
        SmallServer(answerOf("403 Forbidden", """{"error":{"message":"File is in use"}}""")).use { server ->
            val answer = send(server, file.size.toLong()) { ByteArrayInputStream(file) } as Answer.Answered

            assertEquals(403, answer.status)
            assertTrue(String(answer.body).contains("File is in use"))
        }
    }

    @Test
    fun `a file shorter than it said is not passed off as whole`() {
        SmallServer(answerOf("201 Created", "{}")).use { server ->
            val answer = send(server, file.size + 1L) { ByteArrayInputStream(file) }

            assertEquals(Answer.Unreadable, answer)
        }
    }

    @Test
    fun `a file that cannot be opened or read is told apart from a broken link`() {
        SmallServer(answerOf("201 Created", "{}")).use { server ->
            val missing = send(server, 1) { null }
            val refused = send(server, 1) { fromAnotherApp { throw SecurityException("no longer yours") } }

            assertEquals(Answer.Unreadable, missing)
            assertEquals(Answer.Unreadable, refused)
        }
    }

    @Test
    fun `one called off in the middle says so`() {
        SmallServer(answerOf("201 Created", "{}")).use { server ->
            val stopper = Stopper()
            val calledOffWhileRead =
                object : InputStream() {
                    override fun read(): Int = 0

                    override fun read(into: ByteArray, from: Int, length: Int): Int {
                        stopper.callOff()

                        return length
                    }
                }

            val answer = send(server, 10L * PIECE_OF_A_FILE, stopper) { calledOffWhileRead }

            assertEquals(Answer.CalledOff, answer)
        }
    }

    @Test
    fun `a printer that is not there is a lost link`() {
        val gone = SmallServer(ByteArray(0)).also { it.close() }

        val answer =
            post(requestTo(gone.address, null, PATIENCE) { emptyList() }, form, 3, { ByteArrayInputStream(file) }, Stopper()) {}

        assertEquals(Answer.Lost, answer)
    }

    @Test
    fun `a reading that fails part of the way says the file could not be read`() {
        SmallServer(answerOf("201 Created", "{}")).use { server ->
            val broken =
                object : InputStream() {
                    override fun read(): Int = throw IOException("gone")

                    override fun read(into: ByteArray, from: Int, length: Int): Int = throw IOException("gone")
                }

            assertEquals(Answer.Unreadable, send(server, 100) { broken })
        }
    }

    @Test
    fun `a provider that throws while the file is read ends the upload and not the app`() {
        SmallServer(answerOf("201 Created", "{}")).use { server ->
            val source =
                object : InputStream() {
                    override fun read(): Int = throw IllegalStateException()

                    override fun read(into: ByteArray, from: Int, length: Int): Int = throw NullPointerException()
                }

            assertEquals(Answer.Unreadable, send(server, 100) { ReadFromAnotherApp(source) })
        }
    }
}
