package tiller.phone.viewer

import java.util.concurrent.Executor
import uniffi.tiller_mobile.ViewerLoadInterface

class ToolpathReel(private val work: Executor) {
    private var current: ViewerLoadInterface? = null

    @Volatile private var turn = 0

    @Synchronized
    fun start(load: ViewerLoadInterface, fetch: (ViewerLoadInterface, () -> Boolean) -> Unit) {
        current?.callOff()
        current = load

        val mine = ++turn

        work.execute {
            fetch(load) { mine == turn }
            forget(mine)
        }
    }

    fun callOff() = end(ViewerLoadInterface::callOff)

    fun cut() = end(ViewerLoadInterface::wasCut)

    @Synchronized
    private fun end(tell: (ViewerLoadInterface) -> Unit) {
        turn += 1
        current?.let(tell)
        current = null
    }

    @Synchronized
    private fun forget(mine: Int) {
        if (mine == turn) {
            current = null
        }
    }
}
