package tiller.phone.printer

import java.util.concurrent.Executor

class Waiting : Executor {
    private val work = ArrayDeque<Runnable>()

    override fun execute(task: Runnable) {
        work += task
    }

    fun runAll(): Int {
        var done = 0

        while (work.isNotEmpty()) {
            work.removeFirst().run()
            done += 1
        }

        return done
    }
}
