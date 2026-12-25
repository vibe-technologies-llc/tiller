package tiller.phone.page.card

import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import tiller.phone.part.DialSlider
import tiller.phone.part.HeldSwitch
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
                Row {
                    Text(fan.name, Modifier.weight(1f))
                    fan.turns?.let { Quiet("$it  ") }
                    Text(fan.dial.shown, style = Figures)
                }
            }
        }
        outputs.pins.forEach { PinRow(it, line) }
        outputs.filamentSensors.forEach { sensor ->
            Row {
                Text(sensor.name, Modifier.weight(1f))
                StateWords(sensor.words, sensor.tone)
            }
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
