package tiller.phone.printer

import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.tiller_mobile.PrinterArea

class HandOverTest {
    private val main = Waiting()
    private val read = mutableListOf<Set<PrinterArea>>()
    private val handOver = HandOver(main) { read += it }

    @Test
    fun `nothing is read on the thread that tells`() {
        handOver.changed(listOf(PrinterArea.PRINT))

        assertTrue(read.isEmpty())

        main.runAll()

        assertEquals(listOf(setOf(PrinterArea.PRINT)), read)
    }

    @Test
    fun `what is told before the main thread comes to it is read once`() {
        handOver.changed(listOf(PrinterArea.PRINT))
        handOver.changed(listOf(PrinterArea.PRINT, PrinterArea.FILES))

        assertEquals(1, main.runAll())
        assertEquals(listOf(setOf(PrinterArea.PRINT, PrinterArea.FILES)), read)
    }

    @Test
    fun `what is told while reading is read afterwards`() {
        lateinit var telling: HandOver
        telling =
            HandOver(main) { areas ->
                read += areas

                if (read.size == 1) {
                    telling.changed(listOf(PrinterArea.FILES))
                }
            }

        telling.changed(listOf(PrinterArea.PRINT))
        main.runAll()

        assertEquals(listOf(setOf(PrinterArea.PRINT), setOf(PrinterArea.FILES)), read)
    }

    @Test
    fun `nothing is read once the printer was left`() {
        handOver.changed(listOf(PrinterArea.PRINT))
        handOver.close()
        main.runAll()

        assertTrue(read.isEmpty())
    }

    @Test
    fun `everything told from several threads is read on one`() {
        val main = Executors.newSingleThreadExecutor()
        val told = Executors.newFixedThreadPool(4)
        val seen = mutableSetOf<PrinterArea>()
        val readers = mutableSetOf<Thread>()
        val handOver =
            HandOver(main) { areas ->
                seen += areas
                readers += Thread.currentThread()
            }

        repeat(50) { PrinterArea.entries.forEach { told.execute { handOver.changed(listOf(it)) } } }
        told.shutdown()

        assertTrue(told.awaitTermination(10, TimeUnit.SECONDS))

        main.shutdown()

        assertTrue(main.awaitTermination(10, TimeUnit.SECONDS))
        assertEquals(PrinterArea.entries.toSet(), seen)
        assertEquals(1, readers.size)
    }
}
