package tiller.phone.file

import java.net.HttpURLConnection

class Stopper {
    @Volatile
    var isCalledOff = false
        private set

    private var connection: HttpURLConnection? = null

    @Synchronized
    fun holds(taken: HttpURLConnection) {
        connection = taken

        if (isCalledOff) {
            taken.disconnect()
        }
    }

    @Synchronized
    fun callOff() {
        isCalledOff = true
        connection?.disconnect()
    }
}
