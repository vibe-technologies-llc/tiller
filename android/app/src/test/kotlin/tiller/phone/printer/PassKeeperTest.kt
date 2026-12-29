package tiller.phone.printer

import java.io.File
import java.util.ArrayDeque
import java.util.concurrent.Executor
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import tiller.phone.store.CredentialEncryption
import tiller.phone.store.CredentialStore

private const val NOT_KEPT = "The sign-in could not be kept on this device."
private const val NOT_DELETED = "The sign-in at Cloudflare was not deleted"

private class QueuedExecutor : Executor {
    private val pending = ArrayDeque<Runnable>()

    override fun execute(command: Runnable) {
        pending.addLast(command)
    }

    fun drain() {
        while (pending.isNotEmpty()) {
            pending.removeFirst().run()
        }
    }
}

private class SwitchableEncryption : CredentialEncryption {
    var shouldFailEncrypt = false

    override fun decrypt(encrypted: ByteArray): JSONObject? =
        runCatching { JSONObject(encrypted.decodeToString()) }.getOrNull()

    override fun encrypt(credentials: JSONObject): ByteArray? =
        if (shouldFailEncrypt) null else credentials.toString().encodeToByteArray()
}

class PassKeeperTest {
    @get:Rule val folder = TemporaryFolder()

    private val file by lazy { File(folder.root, "credentials.bin") }

    @Test
    fun `a press forgets the kept pass and leaves the credential`() {
        val encryption = SwitchableEncryption()
        val store = CredentialStore(file, encryption)
        val keeping = QueuedExecutor()
        val main = QueuedExecutor()
        val troubles = mutableListOf<Pair<String, String>>()
        val forgottenInConnection = mutableListOf<String>()

        store.write("shed", "api-key")
        store.writePass("shed", "cf-pass")

        val keeper = PassKeeper(store::writePass, keeping, main, NOT_KEPT, NOT_DELETED) { id, words ->
            troubles += id to words
        }

        keeper.signOut("shed") { forgottenInConnection += "shed" }
        keeping.drain()
        main.drain()

        assertEquals(listOf("shed"), forgottenInConnection)
        assertNull(store.read("shed").pass)
        assertEquals("api-key", store.read("shed").credential)
        assertTrue(troubles.isEmpty())
    }

    @Test
    fun `a pass renewed just before does not come back`() {
        val encryption = SwitchableEncryption()
        val store = CredentialStore(file, encryption)
        val keeping = QueuedExecutor()
        val main = QueuedExecutor()

        store.writePass("shed", "first-pass")

        val keeper = PassKeeper(store::writePass, keeping, main, NOT_KEPT, NOT_DELETED) { _, _ -> }

        keeper.fromConnection("shed", "renewed-before-press")
        keeper.signOut("shed") {}
        keeper.fromConnection("shed", "renewed-before-take-pass-ran")
        keeping.drain()
        main.drain()

        assertNull(store.read("shed").pass)

        keeper.fromConnection("shed", null)
        keeper.signedIn("shed", "fresh-sign-in")
        keeping.drain()
        main.drain()

        assertEquals("fresh-sign-in", store.read("shed").pass)
    }

    @Test
    fun `a kept pass that cannot be read is forgotten and the credential stays`() {
        val encryption = SwitchableEncryption()
        val store = CredentialStore(file, encryption)
        val keeping = QueuedExecutor()
        val main = QueuedExecutor()

        store.write("shed", "api-key")
        store.writePass("shed", "unreadable-pass")

        val keeper = PassKeeper(store::writePass, keeping, main, NOT_KEPT, NOT_DELETED) { _, _ -> }

        keeper.opened("shed")
        keeper.rejected("shed")
        keeping.drain()
        main.drain()

        assertNull(store.read("shed").pass)
        assertEquals("api-key", store.read("shed").credential)
    }

    @Test
    fun `a failed deletion is told`() {
        val encryption = SwitchableEncryption()
        val store = CredentialStore(file, encryption)
        val keeping = QueuedExecutor()
        val main = QueuedExecutor()
        val troubles = mutableListOf<Pair<String, String>>()

        store.writePass("shed", "cf-pass")
        encryption.shouldFailEncrypt = true

        val keeper = PassKeeper(store::writePass, keeping, main, NOT_KEPT, NOT_DELETED) { id, words ->
            troubles += id to words
        }

        keeper.signOut("shed") {}
        keeping.drain()
        main.drain()

        assertEquals(listOf("shed" to NOT_DELETED), troubles)
    }
}
