package tiller.phone.page.card

import androidx.compose.runtime.Composable
import tiller.phone.part.HeldSwitch
import tiller.phone.part.Panel
import tiller.phone.printer.Line

@Composable
fun LightsCard(title: String, line: Line) {
    val outputs = line.showing.outputs

    Panel(title, outputs.isOld) {
        outputs.lights.forEach { light -> HeldSwitch(light.name, light.isOn, light.switch, line.presses) }
    }
}
