package tiller.phone.file

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

data class Described(val uri: Uri, val name: String, val size: Long?)

class Documents(private val resolver: ContentResolver) {
    fun describe(uri: Uri): Described {
        if (!isAllowedFrom(uri.scheme)) {
            return Described(uri, "", null)
        }

        var name = ""
        var declared: Long? = null

        val size =
            try {
                fromAnotherApp {
                    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)
                        ?.use {
                            if (it.moveToFirst()) {
                                name = it.getString(0).orEmpty()
                                declared = if (it.isNull(1)) null else it.getLong(1)
                            }
                        }
                }

                sizeOf(declared) { read(uri) }
            } catch (_: IOException) {
                null
            }

        return Described(uri, name, size)
    }

    fun nameOf(uri: Uri): String {
        if (!isAllowedFrom(uri.scheme)) {
            return ""
        }

        return try {
            fromAnotherApp {
                resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                    if (it.moveToFirst()) it.getString(0).orEmpty() else ""
                } ?: ""
            }
        } catch (_: IOException) {
            ""
        }
    }

    fun read(uri: Uri): InputStream? = fromAnotherApp { resolver.openInputStream(uri) }?.let(::ReadFromAnotherApp)

    fun write(uri: Uri): OutputStream? =
        fromAnotherApp { resolver.openOutputStream(uri, "wt") }?.let(::WrittenIntoAnotherApp)

    fun delete(uri: Uri): Boolean =
        try {
            fromAnotherApp { DocumentsContract.deleteDocument(resolver, uri) }
        } catch (_: IOException) {
            false
        }
}
