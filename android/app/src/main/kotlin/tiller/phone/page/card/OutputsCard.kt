package tiller.phone.page.card

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.unit.dp
import tiller.phone.part.DialSlider
import tiller.phone.part.HeldSwitch
import tiller.phone.part.LabeledRow
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import uniffi.tiller_mobile.ShownPin

@Composable
fun OutputsCard(title: String, line: Line) {
    val outputs = line.showing.outputs

    Panel(title, outputs.isOld) {
        outputs.refused?.let { Quiet(it) }
        outputs.fans.forEach { fan ->
            if (fan.isSettable) {
                DialSlider(fan.name, fan.dial, line.presses, fan.turns)
            } else {
                LabeledRow(
                    leading = { Text(fan.name) },
                    trailing = {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            fan.turns?.let { Quiet(it, softWrap = false) }
                            Text(fan.dial.shown, style = Figures, softWrap = false)
                        }
                    },
                )
            }
        }
        outputs.pins.forEach { PinRow(it, line) }
        outputs.filamentSensors.forEach { sensor ->
            LabeledRow(
                leading = { Text(sensor.name) },
                trailing = { StateWords(sensor.words, sensor.tone) },
            )
        }
    }
}

@Composable
private fun PinRow(pin: ShownPin, line: Line) {
    when (val dial = pin.dial) {
        null -> HeldSwitch(pin.name, pin.isOn, pin.switch, line.presses)
        else -> DialSlider(pin.name, dial, line.presses)
    }
}
