package tiller.phone.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PictureSizeTest {
    @Test
    fun `a view within the limits is asked for as it is`() {
        assertEquals(PictureSize(1080, 1400, 2.0), pictureSizeFor(1080, 1400, 2f))
    }

    @Test
    fun `no picture is asked for before the view has a size`() {
        assertNull(pictureSizeFor(0, 800, 2f))
        assertNull(pictureSizeFor(800, 0, 2f))
    }

    @Test
    fun `a view too large for the boundary is scaled down and keeps its shape`() {
        val size = pictureSizeFor(6000, 3000, 2f)!!

        assertTrue(size.width <= 4096)
        assertTrue(size.width.toLong() * size.height <= 4096L * 2048)
        assertEquals(2.0, size.width.toDouble() / size.height, 0.01)
    }

    @Test
    fun `a finger is told in pixels of the picture as asked`() {
        val size = PictureSize(400, 200, 1.0)

        assertEquals(100.0, size.atX(200f, 800), 0.001)
        assertEquals(50.0, size.atY(100f, 400), 0.001)
    }

    @Test
    fun `the density shrinks with the picture and is held to the highest`() {
        assertEquals(10.0, pictureSizeFor(100, 100, 12f)!!.density, 0.0)
        assertEquals(1.0, pictureSizeFor(8192, 100, 2f)!!.density, 0.001)
    }
}
