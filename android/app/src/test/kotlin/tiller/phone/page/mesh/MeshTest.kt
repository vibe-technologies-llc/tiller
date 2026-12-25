package tiller.phone.page.mesh

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterMeshDeed
import uniffi.tiller_mobile.PrinterProbeWay

class MeshTest {
    private val usual: PrinterAction = PrinterAction.Mesh(PrinterMeshDeed.Measure("default", PrinterProbeWay.SCAN))

    @Test
    fun `a mesh is kept under the name that was typed`() {
        val named = PrinterAction.Mesh(PrinterMeshDeed.Measure("PEI", PrinterProbeWay.SCAN))

        assertEquals(named, measureAs(usual, "PEI"))
    }

    @Test
    fun `with nothing typed it is kept under the usual name`() {
        assertEquals(usual, measureAs(usual, "  "))
    }

    @Test
    fun `cells are square while there is room below`() {
        val room = MeshRoom(width = 540f, beside = 40f, under = 20f, columns = 5, rows = 5, tallest = 800f)

        assertEquals(100f, room.cellWidth)
        assertEquals(100f, room.cellHeight)
        assertEquals(520f, room.height)
        assertEquals(240f, room.left(2))
    }

    @Test
    fun `cells are flattened where the map would be taller than allowed`() {
        val room = MeshRoom(width = 1040f, beside = 40f, under = 20f, columns = 5, rows = 5, tallest = 320f)

        assertEquals(60f, room.cellHeight)
        assertEquals(320f, room.height)
    }
}
