package tiller.phone.printer

import java.util.concurrent.Executor
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

class Hands(val main: Executor) {
    val stopping: ExecutorService = Executors.newSingleThreadExecutor { work ->
        Thread(work, "stopping").apply { priority = Thread.MAX_PRIORITY }
    }

    val keeping: ExecutorService = Executors.newSingleThreadExecutor { work -> Thread(work, "keeping") }
}
