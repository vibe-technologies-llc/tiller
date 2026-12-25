package tiller.phone.picture

import org.junit.Assert.assertEquals
import org.junit.Test

class FramesTest {
    @Test
    fun `a picture is decoded at the smallest size still no smaller than its view`() {
        assertEquals(1, sampleFor(longest = 640, largestSide = 640))
        assertEquals(1, sampleFor(longest = 1280, largestSide = 1000))
        assertEquals(2, sampleFor(longest = 1280, largestSide = 640))
        assertEquals(4, sampleFor(longest = 1920, largestSide = 400))
        assertEquals(1, sampleFor(longest = 1920, largestSide = 0))
    }
}
