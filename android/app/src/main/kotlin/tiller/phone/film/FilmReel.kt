package tiller.phone.film

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.util.concurrent.Executor

sealed interface Reel {
    data class Fetching(val share: Float?) : Reel

    data class Ready(val file: File) : Reel

    data class Failed(val trouble: FilmTrouble) : Reel
}

private const val SHARES_TOLD = 100

class FilmReel(private val folder: File, private val work: Executor, private val main: Executor) {
    var reel by mutableStateOf<Reel?>(null)
        private set

    private var film: String? = null

    @Volatile private var turn = 0

    init {
        work.execute(::sweep)
    }

    fun load(wanted: String, fetch: (File, (Float?) -> Boolean) -> Unit) {
        if (wanted == film && reel !is Reel.Failed) {
            return
        }

        film = wanted
        reel = Reel.Fetching(null)

        val mine = ++turn

        work.execute { fetchOnThisThread(mine, fetch) }
    }

    fun drop() {
        film = null
        reel = null
        turn += 1
        work.execute(::sweep)
    }

    private fun fetchOnThisThread(mine: Int, fetch: (File, (Float?) -> Boolean) -> Unit) {
        sweep()

        if (mine != turn) {
            return
        }

        folder.mkdirs()

        val file = File(folder, "film-$mine.mp4")
        var told = -1
        val outcome =
            try {
                fetch(file) { share ->
                    val step = share?.let { (it * SHARES_TOLD).toInt() } ?: -1

                    if (step != told) {
                        told = step
                        show(mine, Reel.Fetching(share))
                    }

                    mine == turn
                }
                Reel.Ready(file)
            } catch (trouble: FilmTrouble) {
                file.delete()
                Reel.Failed(trouble)
            }

        show(mine, outcome)
    }

    private fun show(mine: Int, shown: Reel) {
        main.execute {
            if (mine == turn) {
                reel = shown
            }
        }
    }

    private fun sweep() {
        folder.listFiles()?.forEach { it.delete() }
    }
}
