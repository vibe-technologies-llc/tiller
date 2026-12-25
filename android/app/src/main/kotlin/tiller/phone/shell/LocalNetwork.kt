package tiller.phone.shell

import android.Manifest.permission.ACCESS_LOCAL_NETWORK
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.theme.LocalPaint

class LocalNetwork(
    private val activity: ComponentActivity,
    private val onAllowed: () -> Unit,
    private val openSettings: () -> Unit,
) {
    private val question = activity.registerForActivityResult(RequestPermission(), ::hear)

    var isAllowed by mutableStateOf(true)
        private set

    fun lookAgain() {
        isAllowed = isAllowedNow()
    }

    fun ask() {
        if (!isAllowedNow()) {
            question.launch(ACCESS_LOCAL_NETWORK)
        }
    }

    fun askByAPress() {
        val mayBeAsked =
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.CINNAMON_BUN &&
                activity.shouldShowRequestPermissionRationale(ACCESS_LOCAL_NETWORK)

        if (mayBeAsked) ask() else openSettings()
    }

    private fun hear(isGranted: Boolean) {
        isAllowed = isGranted

        if (isGranted) {
            onAllowed()
        }
    }

    private fun isAllowedNow() =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.CINNAMON_BUN ||
            activity.checkSelfPermission(ACCESS_LOCAL_NETWORK) == PERMISSION_GRANTED
}

@Composable
fun NetworkRefused(network: LocalNetwork) {
    if (network.isAllowed) {
        return
    }

    Row(
        Modifier.fillMaxWidth().background(LocalPaint.current.raised).padding(start = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Quiet(stringResource(R.string.network_refused), Modifier.weight(1f).padding(vertical = 8.dp))
        PressButton(stringResource(R.string.allow), network::askByAPress, look = Look.BARE)
    }
}
