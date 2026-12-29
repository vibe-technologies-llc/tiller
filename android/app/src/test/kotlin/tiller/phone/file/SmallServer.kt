package tiller.phone.file

import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

class Heard(val head: String, val body: ByteArray)

class SmallServer(private val answer: ByteArray) : AutoCloseable {
    private val socket = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
    private val request = CompletableFuture<Heard>()

    val address = "http://127.0.0.1:${socket.localPort}/server/files/upload"

    init {
        thread {
            socket.accept().use { client ->
                val heard = read(client.getInputStream())

                request.complete(heard)
                client.getOutputStream().apply {
                    write(answer)
                    flush()
                }
            }
        }
    }

    fun heard(): Heard = request.get(10, TimeUnit.SECONDS)

    val hasHeard: Boolean
        get() = request.isDone

    override fun close() = socket.close()

    private fun read(wire: InputStream): Heard {
        val head = StringBuilder()

        while (!head.endsWith("\r\n\r\n")) {
            head.append(wire.read().toChar())
        }

        val length =
            head.lines()
                .firstOrNull { it.startsWith("Content-Length:", ignoreCase = true) }
                ?.substringAfter(':')
                ?.trim()
                ?.toInt() ?: 0
        val body = ByteArrayOutputStream()
        val piece = ByteArray(4096)

        while (body.size() < length) {
            val count = wire.read(piece, 0, minOf(piece.size, length - body.size()))

            if (count < 0) {
                break
            }

            body.write(piece, 0, count)
        }

        return Heard(head.toString(), body.toByteArray())
    }
}

fun answerOf(status: String, body: String): ByteArray =
    "HTTP/1.1 $status\r\nContent-Length: ${body.toByteArray().size}\r\nConnection: close\r\n\r\n$body".toByteArray()
