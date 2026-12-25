package tiller.phone.page.machine

import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import tiller.phone.R
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.SheetButton
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownPowerDevice

@Composable
fun PowerPanel(devices: List<ShownPowerDevice>, line: Line) {
    var openName by rememberSaveable { mutableStateOf<String?>(null) }

    Panel(stringResource(R.string.power_devices)) {
        devices.forEachIndexed { index, device ->
            if (index > 0) {
                HorizontalDivider(color = LocalPaint.current.border)
            }

            OpenRow({ openName = device.name }) { Device(device) }
        }
    }

    devices.find { it.name == openName }?.let { device ->
        Sheet(device.name, { openName = null }) {
            Device(device, isNamed = false)
            device.switch?.let { button -> SheetButton(button, line.presses, { openName = null }) }
        }
    }
}

@Composable
private fun Device(device: ShownPowerDevice, isNamed: Boolean = true) {
    if (isNamed) {
        Text(device.name)
    }

    Quiet(device.about)
    StateWords(device.state, device.tone)
    device.trouble?.let { Quiet(it) }
    device.afterwards?.let { Quiet(it) }
}
