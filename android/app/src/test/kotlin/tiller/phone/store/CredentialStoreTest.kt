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
