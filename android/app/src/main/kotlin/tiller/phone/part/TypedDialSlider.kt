package tiller.phone.part

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.printer.Presses
import tiller.phone.printer.TypedEntry
import tiller.phone.theme.Figures
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownDial
import uniffi.tiller_mobile.typedSetting
import uniffi.tiller_mobile.writtenNumber

@Composable
fun TypedDialSlider(name: String, dial: ShownDial, presses: Presses) {
    val focus = LocalFocusManager.current

    var typed by rememberSaveable(dial.control) { mutableStateOf<String?>(null) }
    var held by remember(dial.control) { mutableStateOf<Double?>(null) }

    val entry = TypedEntry(typed)
    val reported = writtenNumber(dial.scale, dial.value)
    val shown = entry.shown(reported, held?.let { writtenNumber(dial.scale, it) })
    val set = typedSetting(dial, entry.entered(reported))

    val enter = {
        presses.press(set.button.action)
        typed = entry.sent(set.button.refused).typed

        if (set.button.refused == null) {
            focus.clearFocus()
        }
    }

    Column {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Field(
                stringResource(R.string.in_unit, name, dial.scale.unit),
                shown,
                { typed = entry.typing(it, shown).typed },
                Modifier.weight(1f),
                problem = set.problem,
                style = Figures,
                keyboard = KeyboardType.Decimal,
                onEnter = enter,
            )
            PressButton(stringResource(R.string.set), enter, spoken = set.button.label, refused = set.button.refused)
        }
        ValueSlider(
            name,
            dial.control,
            dial.value,
            dial.shown,
            dial.scale,
            dial.refused,
            isHeaded = false,
            onHeld = {
                held = it
                typed = entry.dragged(it?.let { value -> writtenNumber(dial.scale, value) }).typed
            },
        ) { value, answered ->
            presses.press(PrinterAction.Tune(dial.control, value), answered)
        }
    }
}
