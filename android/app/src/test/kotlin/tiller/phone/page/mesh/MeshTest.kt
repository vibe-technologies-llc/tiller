package tiller.phone.page.mesh

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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

    @Test
    fun `a point inside the map finds its cell and edges stay in bounds`() {
        val room = MeshRoom(width = 540f, beside = 40f, under = 20f, columns = 5, rows = 5, tallest = 800f)

        assertEquals(MeshCell(0, 0), room.cellUnder(40f, 0f))
        assertEquals(MeshCell(0, 0), room.cellUnder(139.9f, 99.9f))
        assertEquals(MeshCell(1, 0), room.cellUnder(140f, 0f))
        assertEquals(MeshCell(2, 3), room.cellUnder(290f, 350f))
        assertEquals(MeshCell(4, 4), room.cellUnder(539.9f, 499.9f))
    }

    @Test
    fun `the room beside and under the map and anything outside gives no cell`() {
        val room = MeshRoom(width = 540f, beside = 40f, under = 20f, columns = 5, rows = 5, tallest = 800f)

        assertNull(room.cellUnder(0f, 10f))
        assertNull(room.cellUnder(39.9f, 10f))
        assertNull(room.cellUnder(-5f, 10f))
        assertNull(room.cellUnder(100f, -1f))
        assertNull(room.cellUnder(540f, 10f))
        assertNull(room.cellUnder(100f, 500f))
        assertNull(room.cellUnder(100f, 515f))
        assertNull(room.cellUnder(Float.NaN, 10f))
        assertNull(room.cellUnder(100f, Float.POSITIVE_INFINITY))
    }

    @Test
    fun `an empty or zero-width map gives no cell`() {
        val empty = MeshRoom(width = 540f, beside = 40f, under = 20f, columns = 0, rows = 5, tallest = 800f)
        val narrow = MeshRoom(width = 40f, beside = 40f, under = 20f, columns = 5, rows = 5, tallest = 800f)

        assertNull(empty.cellUnder(100f, 100f))
        assertNull(narrow.cellUnder(40f, 10f))
    }
}
