package tiller.phone.part

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import tiller.phone.printer.Presses
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownButton

@Composable
fun HeldSwitch(name: String, isOn: Boolean, button: ShownButton, presses: Presses) {
    SwitchRow(name, isOn, button.refused == null) { presses.press(button.action) }
}

@Composable
fun SwitchRow(name: String, isOn: Boolean, isEnabled: Boolean = true, onTurn: (Boolean) -> Unit) {
    val paint = LocalPaint.current

    Row(
        Modifier.fillMaxWidth()
            .heightIn(min = 48.dp)
            .toggleable(isOn, enabled = isEnabled, role = Role.Switch, onValueChange = onTurn),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f))
        Switch(
            isOn,
            onCheckedChange = null,
            enabled = isEnabled,
            colors =
                SwitchDefaults.colors(
                    checkedTrackColor = paint.accent,
                    checkedThumbColor = paint.accentInk,
                    uncheckedTrackColor = paint.raised,
                    uncheckedThumbColor = paint.muted,
                    uncheckedBorderColor = paint.muted,
                ),
        )
    }
}
