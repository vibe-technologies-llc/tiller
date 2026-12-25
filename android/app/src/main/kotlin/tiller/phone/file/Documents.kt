package tiller.phone.file

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

data class Described(val uri: Uri, val name: String, val size: Long)

class Documents(private val resolver: ContentResolver) {
    fun describe(uri: Uri): Described? {
        if (!isAllowedFrom(uri.scheme)) {
            return null
        }

        return try {
            var name = ""
            var declared: Long? = null

            resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
                if (it.moveToFirst()) {
                    name = it.getString(0).orEmpty()
                    declared = if (it.isNull(1)) null else it.getLong(1)
                }
            }

            sizeOf(declared) { read(uri) }?.let { Described(uri, name, it) }
        } catch (_: IOException) {
            null
        } catch (_: SecurityException) {
            null
        }
    }

    fun read(uri: Uri): InputStream? = resolver.openInputStream(uri)

    fun write(uri: Uri): OutputStream? = resolver.openOutputStream(uri, "wt")

    fun delete(uri: Uri): Boolean =
        try {
            DocumentsContract.deleteDocument(resolver, uri)
        } catch (_: IOException) {
            false
        } catch (_: SecurityException) {
            false
        } catch (_: UnsupportedOperationException) {
            false
        } catch (_: IllegalArgumentException) {
            false
        }
}
