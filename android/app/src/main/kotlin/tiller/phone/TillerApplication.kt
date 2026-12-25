package tiller.phone

import android.app.Application
import android.os.Handler
import android.os.Looper

class TillerApplication : Application() {
    private val main by lazy { Handler(Looper.getMainLooper()) }

    val desk by lazy { Desk(this, main::post) }
}
