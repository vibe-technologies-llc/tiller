package tiller.phone.printer

import java.util.concurrent.Executor
import uniffi.tiller_mobile.PrinterArea
import uniffi.tiller_mobile.PrinterListener

class HandOver(private val main: Executor, private val read: (Set<PrinterArea>) -> Unit) : PrinterListener {
    private val waiting = mutableSetOf<PrinterArea>()
    private var isClosed = false

    override fun changed(areas: List<PrinterArea>) {
        val isFirst = synchronized(waiting) { waiting.isEmpty().also { waiting += areas } }

        if (isFirst && areas.isNotEmpty()) {
            main.execute(::deliver)
        }
    }

    fun close() {
        isClosed = true
    }

    private fun deliver() {
        val areas = synchronized(waiting) { waiting.toSet().also { waiting.clear() } }

        if (!isClosed) {
            read(areas)
        }
    }
}
