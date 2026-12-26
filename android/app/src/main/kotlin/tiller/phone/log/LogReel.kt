package tiller.phone.log

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.io.IOException
import java.util.concurrent.Executor
import tiller.phone.picture.Pictures
import uniffi.tiller_mobile.ShownAddress

sealed interface LogResult {
    data object Fetching : LogResult

    data class Ready(val file: File) : LogResult

    data object Failed : LogResult
}

class LogReel(
    private val folder: File,
    private val work: Executor,
    private val main: Executor,
    private val pictures: Pictures,
) {
    var result by mutableStateOf<LogResult?>(null)
        private set

    private var turn = 0

    fun open(address: String) {
        val mine = ++turn
        result = LogResult.Fetching

        work.execute {
            folder.mkdirs()
            val file = File(folder, "log-$mine.log")
            val isFetched = try {
                fetchLog(address, file)
                true
            } catch (_: IOException) {
                file.delete()
                false
            }

            main.execute {
                if (mine != turn) {
                    file.delete()
                } else if (isFetched) {
                    result = LogResult.Ready(file)
                } else {
                    result = LogResult.Failed
                }
            }
        }
    }

    fun shared() {
        result = null
    }

    fun drop() {
        turn += 1
        result = null
        folder.listFiles()?.forEach(File::delete)
    }

    fun close() {
        drop()
        (work as? java.util.concurrent.ExecutorService)?.shutdown()
    }

    private fun fetchLog(address: String, into: File) {
        val place = ShownAddress(address, isAtThePrinter = true)
        val fetched = pictures.open(place) { connection ->
            if (connection.responseCode != 200) {
                false
            } else {
                connection.inputStream.use { input ->
                    into.outputStream().use { output -> input.copyTo(output) }
                }
                true
            }
        }

        if (fetched != true) {
            throw IOException()
        }
    }
}
