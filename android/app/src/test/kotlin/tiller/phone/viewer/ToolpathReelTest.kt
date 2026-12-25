package tiller.phone.viewer

import java.io.ByteArrayOutputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test
import tiller.phone.printer.Waiting
import uniffi.tiller_mobile.ViewerLoadInterface

private class Heard : ViewerLoadInterface {
    val bytes = ByteArrayOutputStream()
    val told = mutableListOf<String>()

    override fun address() = "/server/files/gcodes/a.gcode"

    override fun read(piece: ByteArray) = bytes.write(piece)

    override fun hasReadAll() {
        told += "all"
    }

    override fun wasRefused(status: UShort, body: ByteArray) {
        told += "refused $status"
    }

    override fun wasCut() {
        told += "cut"
    }

    override fun callOff() {
        told += "called off"
    }
}

class ToolpathReelTest {
    private val work = Waiting()
    private val bytes = ByteArray(200_000) { it.toByte() }

    @Test
    fun `a file is handed over in pieces to its end`() {
        val load = Heard()

        feed(bytes.inputStream(), bytes.size.toLong(), load) { true }

        assertArrayEquals(bytes, load.bytes.toByteArray())
        assertEquals(listOf("all"), load.told)
    }

    @Test
    fun `a file of unknown length is read to the end of its stream`() {
        val load = Heard()

        feed(bytes.inputStream(), -1, load) { true }

        assertEquals(listOf("all"), load.told)
    }

    @Test
    fun `a file cut short is not taken for a whole one`() {
        val load = Heard()

        feed(bytes.inputStream(), bytes.size + 1L, load) { true }

        assertEquals(listOf("cut"), load.told)
    }

    @Test
    fun `nothing more is read once nobody wants the file`() {
        val load = Heard()

        feed(bytes.inputStream(), bytes.size.toLong(), load) { false }

        assertEquals(0, load.bytes.size())
        assertEquals(emptyList<String>(), load.told)
    }

    @Test
    fun `a file asked for again calls the one before off`() {
        val reel = ToolpathReel(work)
        val first = Heard()
        val wanted = mutableListOf<Boolean>()

        reel.start(first) { _, goesOn -> wanted += goesOn() }
        reel.start(Heard()) { _, goesOn -> wanted += goesOn() }
        work.runAll()

        assertEquals(listOf("called off"), first.told)
        assertEquals(listOf(false, true), wanted)
    }

    @Test
    fun `leaving calls the fetch off and going away says it was cut`() {
        val reel = ToolpathReel(work)
        val left = Heard()
        val gone = Heard()

        reel.start(left) { _, _ -> }
        reel.callOff()
        reel.start(gone) { _, _ -> }
        reel.cut()

        assertEquals(listOf("called off"), left.told)
        assertEquals(listOf("cut"), gone.told)
    }

    @Test
    fun `a fetch that ended is not called off afterwards`() {
        val reel = ToolpathReel(work)
        val load = Heard()

        reel.start(load) { _, _ -> }
        work.runAll()
        reel.callOff()

        assertEquals(emptyList<String>(), load.told)
    }
}
