package tiller.phone.page.machine

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import uniffi.tiller_mobile.ShownCanBus
import uniffi.tiller_mobile.ShownDevice
import uniffi.tiller_mobile.ShownDeviceGroup

@Composable
fun DevicesPanel(groups: List<ShownDeviceGroup>, buses: List<ShownCanBus>, line: Line) {
    Panel(stringResource(R.string.devices)) {
        groups.forEach { group ->
            Heading(group.title)

            if (group.blank.isNotEmpty()) {
                Quiet(group.blank)
            }

            group.rows.forEach { Device(it) }
        }

        if (buses.isNotEmpty()) {
            Heading(stringResource(R.string.can_bus))
        }

        buses.forEach { bus ->
            Text(bus.`interface`)
            Quiet(bus.words)
            ActionButton(bus.look, line.presses)
            bus.boards?.forEach { Device(it) }
        }
    }
}

@Composable
private fun Heading(title: String) {
    Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall)
}

@Composable
private fun Device(device: ShownDevice) {
    Column {
        Text(device.name)
        Quiet(device.words)
        device.path?.let { path ->
            SelectionContainer { Text(path, style = MaterialTheme.typography.bodySmall.merge(Figures)) }
        }
    }
}
