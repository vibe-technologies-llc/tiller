package tiller.phone.store

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import org.json.JSONObject

private const val KEY_ALIAS = "tiller.phone.credentials"
private const val KEY_STORE = "AndroidKeyStore"
private const val TRANSFORMATION = "AES/GCM/NoPadding"
private const val TAG_LENGTH = 128
private const val IV_LENGTH = 12

internal interface CredentialEncryption {
    fun decrypt(encrypted: ByteArray): JSONObject?

    fun encrypt(credentials: JSONObject): ByteArray?
}

class CredentialStore internal constructor(
    private val file: File,
    private val encryption: CredentialEncryption,
) {
    constructor(context: Context) : this(File(context.filesDir, "credentials.bin"), AndroidCredentialEncryption())

    data class ReadResult(val credential: String?, val wasUnreadable: Boolean)

    @Synchronized
    fun read(id: String): ReadResult {
        val credentials = readAll() ?: return ReadResult(null, true)

        return ReadResult(
            if (credentials.has(id) && !credentials.isNull(id)) credentials.getString(id) else null,
            false,
        )
    }

    @Synchronized
    fun write(id: String, credential: String?): Boolean {
        val read = readAll()

        if (credential == null && read != null && !read.has(id)) {
            return true
        }

        val credentials = read ?: JSONObject()

        if (credential == null) {
            credentials.remove(id)
        } else {
            credentials.put(id, credential)
        }

        return writeAll(credentials)
    }

    @Synchronized
    fun forget(id: String): Boolean = write(id, null)

    private fun readAll(): JSONObject? {
        if (!file.exists()) return JSONObject()

        return try {
            encryption.decrypt(file.readBytes())
        } catch (_: IOException) {
            null
        }
    }

    private fun writeAll(credentials: JSONObject): Boolean {
        return try {
            val encrypted = encryption.encrypt(credentials) ?: return false
            val unfinished = File("${file.path}.new")

            file.parentFile?.mkdirs()
            FileOutputStream(unfinished).use { stream ->
                stream.write(encrypted)
                stream.fd.sync()
            }
            Files.move(unfinished.toPath(), file.toPath(), ATOMIC_MOVE, REPLACE_EXISTING)
            true
        } catch (_: Exception) {
            false
        }
    }
}

private class AndroidCredentialEncryption : CredentialEncryption {
    override fun decrypt(encrypted: ByteArray): JSONObject? {
        return try {
            val iv = encrypted.copyOfRange(0, IV_LENGTH)
            val ciphertext = encrypted.copyOfRange(IV_LENGTH, encrypted.size)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_LENGTH, iv))
            JSONObject(cipher.doFinal(ciphertext).decodeToString())
        } catch (_: Exception) {
            null
        }
    }

    override fun encrypt(credentials: JSONObject): ByteArray? {
        return try {
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.ENCRYPT_MODE, key())
            cipher.iv + cipher.doFinal(credentials.toString().toByteArray())
        } catch (_: Exception) {
            null
        }
    }

    private fun key(): SecretKey {
        val keys = KeyStore.getInstance(KEY_STORE).apply { load(null) }
        val existing = keys.getKey(KEY_ALIAS, null) as? SecretKey

        return existing ?: KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEY_STORE).run {
            init(
                KeyGenParameterSpec.Builder(
                    KEY_ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setUserAuthenticationRequired(false)
                    .build()
            )
            generateKey()
        }
    }
}
