package tiller.phone.film

import java.io.File
import java.nio.file.Files
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import tiller.phone.printer.Waiting

class FilmTest {
    private val folder = Files.createTempDirectory("films").toFile()
    private val into = File(folder, "film.mp4")
    private val work = Waiting()
    private val main = Waiting()
    private val bytes = ByteArray(200_000) { it.toByte() }

    @After
    fun sweep() {
        folder.deleteRecursively()
    }

    @Test
    fun `a film is written out whole and its share is told`() {
        val shares = mutableListOf<Float?>()

        saveWithin(bytes.inputStream(), into, bytes.size.toLong(), 1_000_000) { shares.add(it) }

        assertArrayEquals(bytes, into.readBytes())
        assertEquals(1f, shares.last())
    }

    @Test
    fun `a film longer than the bound is not fetched`() {
        assertThrows(FilmTrouble.TooLarge::class.java) {
            saveWithin(bytes.inputStream(), into, bytes.size.toLong(), 1_000) { true }
        }
        assertFalse(into.exists())
    }

    @Test
    fun `a film of unknown length stops at the bound`() {
        assertThrows(FilmTrouble.TooLarge::class.java) {
            saveWithin(bytes.inputStream(), into, -1, 100_000) { true }
        }
    }

    @Test
    fun `a film cut short is not taken for a whole one`() {
        assertThrows(FilmTrouble.NotReached::class.java) {
            saveWithin(bytes.inputStream(), into, bytes.size + 1L, 1_000_000) { true }
        }
    }

    @Test
    fun `a film that was fetched is ready, and dropping it deletes it`() {
        val films = FilmReel(folder, work, main)

        films.load("a") { file, _ -> file.writeText("a") }
        work.runAll()
        main.runAll()

        val ready = films.reel as Reel.Ready

        assertTrue(ready.file.exists())

        films.drop()
        work.runAll()

        assertNull(films.reel)
        assertFalse(ready.file.exists())
    }

    @Test
    fun `a film dropped while it is fetched leaves nothing behind`() {
        val films = FilmReel(folder, work, main)
        var wasStopped = false

        films.load("a") { file, goesOn ->
            file.writeText("half")
            films.drop()
            wasStopped = !goesOn(0.5f)
            throw FilmTrouble.Unwanted()
        }
        work.runAll()
        main.runAll()

        assertTrue(wasStopped)
        assertNull(films.reel)
        assertEquals(0, folder.listFiles()?.size)
    }

    @Test
    fun `why a film could not be fetched is kept, and it can be tried again`() {
        val films = FilmReel(folder, work, main)

        films.load("a") { _, _ -> throw FilmTrouble.NotGiven(404) }
        work.runAll()
        main.runAll()

        assertEquals(404, ((films.reel as Reel.Failed).trouble as FilmTrouble.NotGiven).status)

        films.load("a") { file, _ -> file.writeText("a") }
        work.runAll()
        main.runAll()

        assertTrue(films.reel is Reel.Ready)
    }
}
