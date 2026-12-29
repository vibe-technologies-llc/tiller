package tiller.phone

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import tiller.phone.printer.signInAnswer
import tiller.phone.shell.LocalNetwork
import tiller.phone.shell.Shell
import tiller.phone.theme.Paint
import tiller.phone.theme.TillerTheme

class MainActivity : ComponentActivity() {
    private val desk by lazy { (application as TillerApplication).desk }
    private val network = LocalNetwork(this, { desk.line?.lookNow() }, ::openTheSettingsOfTheApp)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        if (savedInstanceState == null) {
            take(intent)
        } else {
            savedInstanceState.getString(SIGNING_IN)?.let(desk::signInWasInterrupted)
        }

        setContent { App() }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        take(intent)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        desk.entry.waitsFor?.let { outState.putString(SIGNING_IN, it) }
    }

    private fun take(intent: Intent) {
        val answer = signInAnswer(intent.action, intent.dataString, intent.flags, packageName)

        if (answer != null) {
            desk.entry.answer(answer)
        } else {
            arrivedWith(intent)?.let(desk::arrive)
        }
    }

    override fun onStart() {
        super.onStart()
        network.lookAgain()
        desk.comesToTheFront()
        askForNotifications()
    }

    override fun onStop() {
        super.onStop()

        if (!isChangingConfigurations) {
            desk.isGoneToTheBack()
        }
    }

    @Composable
    private fun App() {
        val isDarkAround = isSystemInDarkTheme()
        val paint = remember(isDarkAround, desk.lookChanged) { Paint(desk.look.palette(isDarkAround)) }

        LaunchedEffect(paint.isDark) { drawToTheEdges(paint.isDark) }
        LaunchedEffect(desk.kept.open != null) {
            if (desk.kept.open != null) {
                network.ask()
            }
        }
        LaunchedEffect(desk.line?.showing?.job?.job?.isUnderWay) { askForNotifications() }

        TillerTheme(paint) { Shell(desk, network) }
    }

    private fun drawToTheEdges(isDark: Boolean) {
        val bars =
            if (isDark) {
                SystemBarStyle.dark(Color.TRANSPARENT)
            } else {
                SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
            }

        enableEdgeToEdge(bars, bars)
    }

    private fun openTheSettingsOfTheApp() {
        startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }

    private fun askForNotifications() {
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED &&
            desk.line?.showing?.job?.job?.isUnderWay == true
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), NOTIFICATIONS_REQUEST)
        }
    }

    private companion object {
        const val NOTIFICATIONS_REQUEST = 14
        const val SIGNING_IN = "signingInAt"
    }
}
