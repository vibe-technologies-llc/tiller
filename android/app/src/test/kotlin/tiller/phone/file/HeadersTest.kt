package tiller.phone.file

import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import tiller.phone.picture.Pictures
import uniffi.tiller_mobile.PrinterHeader
import uniffi.tiller_mobile.ShownAddress

private const val PATIENCE = 5_000
private const val PASS = "Authorization: Bearer pass"

private fun outsideIs(origin: String): HeadersFor = { address ->
    if (address.startsWith("$origin/")) listOf(PrinterHeader("Authorization", "Bearer pass")) else emptyList()
}

private fun originOf(server: SmallServer) = server.address.removeSuffix("/server/files/upload")

private fun movedTo(address: String) =
    "HTTP/1.1 302 Found\r\nLocation: $address\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".toByteArray()

class HeadersTest {
    @Test
    fun `a download carries the header for the way outside`() {
        SmallServer(answerOf("200 OK", "G28\n")).use { server ->
            val request = requestTo(server.address, null, PATIENCE, outsideIs(originOf(server)))

            fetch(request, { ByteArrayOutputStream() }, Stopper()) {}

            assertTrue(server.heard().head.contains(PASS))
        }
    }

    @Test
    fun `an upload carries the header for the way outside`() {
        SmallServer(answerOf("201 Created", "{}")).use { server ->
            val request = requestTo(server.address, null, PATIENCE, outsideIs(originOf(server)))
            val form = Form(listOf("root" to "gcodes"), "part.gcode")

            post(request, form, 4, { "G28\n".byteInputStream() }, Stopper()) {}

            assertTrue(server.heard().head.contains(PASS))
        }
    }

    @Test
    fun `an address at home or at another host gets no header`() {
        SmallServer(answerOf("200 OK", "G28\n")).use { server ->
            val request = requestTo(server.address, null, PATIENCE, outsideIs("https://printer.example.com"))

            fetch(request, { ByteArrayOutputStream() }, Stopper()) {}

            assertFalse(server.heard().head.contains("Authorization"))
        }
    }

    @Test
    fun `a redirect is not followed so the header reaches no other host`() {
        SmallServer(answerOf("200 OK", "stolen")).use { other ->
            SmallServer(movedTo(other.address)).use { server ->
                val request = requestTo(server.address, null, PATIENCE, outsideIs(originOf(server)))

                val answer = fetch(request, { error("opened") }, Stopper()) {} as Answer.Answered

                assertEquals(302, answer.status)
                assertFalse(other.hasHeard)
            }
        }
    }

    @Test
    fun `pictures, logs, films and toolpaths carry the header of the address asked and follow nowhere`() {
        SmallServer(answerOf("200 OK", "picture")).use { other ->
            SmallServer(movedTo(other.address)).use { server ->
                val pictures = Pictures({ it.address }, { it.address }, null, outsideIs(originOf(server)))

                val status = pictures.open(ShownAddress(server.address, isAtThePrinter = true)) { it.responseCode }

                assertEquals(302, status)
                assertTrue(server.heard().head.contains(PASS))
                assertFalse(other.hasHeard)
            }
        }
    }
}
