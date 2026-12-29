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

class CredentialStoreTest {
    @get:Rule val folder = TemporaryFolder()

    private val file by lazy { File(folder.root, "credentials.bin") }

    @Test
    fun `credentials can be kept and forgotten without touching printer data`() {
        val store = CredentialStore(file, PlaintextCredentialEncryption())

        assertNull(store.read("shed").credential)
        assertTrue(store.write("shed", "refresh-token"))
        assertEquals("refresh-token", store.read("shed").credential)
        assertTrue(store.forget("shed"))
        assertNull(store.read("shed").credential)
        assertFalse(File(folder.root, "printers.json").exists())
    }

    @Test
    fun `two printers keep sign-ins that do not touch each other`() {
        val store = CredentialStore(file, PlaintextCredentialEncryption())

        store.write("shed", "one")
        store.write("barn", "two")
        store.forget("shed")

        assertNull(store.read("shed").credential)
        assertEquals("two", store.read("barn").credential)
    }

    @Test
    fun `forgetting what was never kept writes nothing`() {
        val store = CredentialStore(file, FailingCredentialEncryption())

        assertTrue(store.forget("shed"))
        assertFalse(file.exists())
    }

    @Test
    fun `unreadable credentials are reported and can be forgotten`() {
        file.writeText("not encrypted")
        val store = CredentialStore(file, PlaintextCredentialEncryption())

        assertTrue(store.read("shed").wasUnreadable)
        assertTrue(store.forget("shed"))
        assertFalse(store.read("shed").wasUnreadable)
    }

    @Test
    fun `a failed encryption reports that the credential was not kept`() {
        val store = CredentialStore(file, FailingCredentialEncryption())

        assertFalse(store.write("shed", "refresh-token"))
        assertFalse(file.exists())
    }

    @Test
    fun `a pass is kept, renewed and forgotten beside the sign-in and never that of another printer`() {
        val store = CredentialStore(file, PlaintextCredentialEncryption())

        store.write("shed", "key")
        store.writePass("shed", "first pass")
        store.writePass("barn", "barn pass")

        assertEquals("first pass", store.read("shed").pass)
        assertEquals("key", store.read("shed").credential)
        assertEquals("barn pass", store.read("barn").pass)
        assertNull(store.read("barn").credential)

        store.writePass("shed", "renewed pass")

        assertEquals("renewed pass", CredentialStore(file, PlaintextCredentialEncryption()).read("shed").pass)

        store.write("shed", null)

        assertEquals("renewed pass", store.read("shed").pass)

        store.writePass("shed", null)

        assertNull(store.read("shed").pass)
        assertEquals("barn pass", store.read("barn").pass)
    }

    @Test
    fun `removing a printer forgets both its sign-in and its pass`() {
        val store = CredentialStore(file, PlaintextCredentialEncryption())

        store.write("shed", "key")
        store.writePass("shed", "pass")
        store.writePass("barn", "barn pass")
        store.forget("shed")

        assertNull(store.read("shed").credential)
        assertNull(store.read("shed").pass)
        assertEquals("barn pass", store.read("barn").pass)
    }

    @Test
    fun `a store written before there were passes opens unchanged`() {
        val before = """{"shed":"refresh-token"}"""

        file.writeText(before)

        val read = CredentialStore(file, PlaintextCredentialEncryption()).read("shed")

        assertEquals("refresh-token", read.credential)
        assertNull(read.pass)
        assertFalse(read.wasUnreadable)
        assertEquals(before, file.readText())
    }

    @Test
    fun `what was read does not print what it holds`() {
        val store = CredentialStore(file, PlaintextCredentialEncryption())

        store.write("shed", "secret-key")
        store.writePass("shed", "secret-pass")

        assertFalse(store.read("shed").toString().contains("secret"))
    }

    @Test
    fun `a pass is written only while the printer still leads outside the same way`() {
        val shed = SavedPrinter("shed", "Shed", "shed.local", away = "https://shed.example.com")
        val kept = Kept(listOf(shed.copy(name = "Renamed", address = "10.0.0.2")))

        assertTrue(kept.stillLeadsOutside(shed))
        assertFalse(Kept().stillLeadsOutside(shed))
        assertFalse(kept.stillLeadsOutside(shed.copy(away = "https://barn.example.com")))
        assertFalse(kept.stillLeadsOutside(shed.copy(away = null)))
    }

    @Test
    fun `only a printer still kept at that address may have its sign-in written`() {
        val shed = SavedPrinter("shed", "Shed", "shed.local")
        val kept = Kept(listOf(shed.copy(name = "Renamed")))

        assertTrue(kept.stillHas(shed))
        assertFalse(Kept().stillHas(shed))
        assertFalse(kept.stillHas(shed.copy(address = "barn.local")))
    }
}

private class PlaintextCredentialEncryption : CredentialEncryption {
    override fun decrypt(encrypted: ByteArray): JSONObject? =
        runCatching { JSONObject(encrypted.decodeToString()) }.getOrNull()

    override fun encrypt(credentials: JSONObject): ByteArray = credentials.toString().encodeToByteArray()
}

private class FailingCredentialEncryption : CredentialEncryption {
    override fun decrypt(encrypted: ByteArray): JSONObject? = null

    override fun encrypt(credentials: JSONObject): ByteArray? = null
}
