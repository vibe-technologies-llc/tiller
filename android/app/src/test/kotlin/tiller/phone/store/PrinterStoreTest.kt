package tiller.phone.store

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class PrinterStoreTest {
    @get:Rule val folder = TemporaryFolder()

    private val file by lazy { File(folder.root, "printers.json") }
    private val workshop = SavedPrinter("a", "Workshop", "voron.local:7125", "likeness", "authority")
    private val attic = SavedPrinter("b", "Attic", "attic.local")

    @Test
    fun `nothing saved yet is an empty list that can be written`() {
        val store = PrinterStore(file)

        assertEquals(Kept(), store.read())
        assertTrue(store.write(Kept(listOf(attic))))
    }

    @Test
    fun `what was saved comes back whole`() {
        val kept = Kept(listOf(workshop, attic), "b", "look")
        val store = PrinterStore(file)

        store.read()
        store.write(kept)

        assertEquals(kept, PrinterStore(file).read())
        assertEquals(listOf("printers.json"), folder.root.list()?.toList())
    }

    @Test
    fun `a file of the first version keeps loading`() {
        file.writeText(
            """{"version": 1, "open": "b", "look": "", "printers": [{"id": "b", "name": "Attic", "address": "attic.local"}]}"""
        )

        assertEquals(Kept(listOf(attic), "b"), PrinterStore(file).read())
    }

    @Test
    fun `a file without an address outside is brought up to date and can then keep one`() {
        file.writeText(
            """{"version": 1, "open": "b", "look": "", "printers": [{"id": "b", "name": "Attic", "address": "attic.local", "likeness": "likeness", "authority": "authority"}]}"""
        )

        val store = PrinterStore(file)
        val kept = store.read()!!
        val outside = kept.printers.single().copy(away = "https://attic.example.com:443", declinedAway = "https://other.example.com")

        assertEquals(SavedPrinter("b", "Attic", "attic.local", "likeness", "authority"), kept.printers.single())
        assertTrue(store.write(kept.copy(printers = listOf(outside))))
        assertEquals(2, JSONObject(file.readText()).getInt("version"))
        assertEquals(listOf(outside), PrinterStore(file).read()!!.printers)
    }

    @Test
    fun `an older file is brought up to date step by step and written as the newest`() {
        val migrations =
            Migrations(
                listOf(
                    { older -> older.put("printers", older.remove("machines")) },
                    { older -> older.put("look", "") },
                )
            )
        val store = PrinterStore(file, migrations)

        file.writeText(
            """{"version": 1, "open": "b", "machines": [{"id": "b", "name": "Attic", "address": "attic.local"}]}"""
        )

        val kept = store.read()

        assertEquals(Kept(listOf(attic), "b"), kept)
        assertTrue(store.write(kept!!))
        assertEquals(3, JSONObject(file.readText()).getInt("version"))
        assertEquals(kept, PrinterStore(file, migrations).read())
    }

    @Test
    fun `a file that cannot be read is never written over`() {
        val unreadable =
            listOf("", "{", """{"version": 1}""", """{"version": 3, "printers": []}""", """{"version": 0, "printers": []}""")

        unreadable.forEach { text ->
            val store = PrinterStore(file)

            file.writeText(text)

            assertNull(text, store.read())
            assertFalse(text, store.write(Kept(listOf(attic))))
            assertEquals(text, file.readText())
        }
    }

    @Test
    fun `starting anew puts the unread file aside and keeps every one of them`() {
        listOf("one", "another").forEach { text ->
            val store = PrinterStore(file)

            file.writeText(text)
            store.read()

            assertTrue(store.putAsideWhatCannotBeRead())
            assertTrue(store.write(Kept()))
        }

        assertEquals("one", File(folder.root, "printers.json.unread-1").readText())
        assertEquals("another", File(folder.root, "printers.json.unread-2").readText())
        assertEquals(Kept(), PrinterStore(file).read())
    }

    @Test
    fun `nothing is written before it was read`() {
        file.writeText("kept")

        assertFalse(PrinterStore(file).write(Kept()))
        assertEquals("kept", file.readText())
    }
}
