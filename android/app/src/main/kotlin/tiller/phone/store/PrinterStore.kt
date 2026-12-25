package tiller.phone.store

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import org.json.JSONException
import org.json.JSONObject

class PrinterStore(private val file: File, private val migrations: Migrations = Migrations.ALL) {
    private var mayBeWritten = false

    @Synchronized
    fun read(): Kept? {
        val kept = if (file.exists()) readFile() else Kept()

        mayBeWritten = kept != null

        return kept
    }

    @Synchronized
    fun write(kept: Kept): Boolean {
        if (!mayBeWritten) {
            return false
        }

        val unfinished = File("${file.path}.new")

        return try {
            FileOutputStream(unfinished).use { stream ->
                stream.write(kept.written(migrations.newest).toByteArray())
                stream.fd.sync()
            }
            Files.move(unfinished.toPath(), file.toPath(), ATOMIC_MOVE, REPLACE_EXISTING)
            true
        } catch (_: IOException) {
            false
        }
    }

    @Synchronized
    fun putAsideWhatCannotBeRead(): Boolean {
        val aside = generateSequence(1, Int::inc).map { File("${file.path}.unread-$it") }.first { !it.exists() }

        return try {
            Files.move(file.toPath(), aside.toPath(), ATOMIC_MOVE)
            mayBeWritten = true
            true
        } catch (_: IOException) {
            false
        }
    }

    private fun readFile(): Kept? =
        try {
            keptIn(migrations.bringUpToDate(JSONObject(file.readText())))
        } catch (_: IOException) {
            null
        } catch (_: JSONException) {
            null
        } catch (_: NewerVersion) {
            null
        }
}
