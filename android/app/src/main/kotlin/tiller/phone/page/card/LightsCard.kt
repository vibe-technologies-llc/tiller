package tiller.phone.page.card

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.graphics.toColorInt
import tiller.phone.R
import tiller.phone.part.HeldSwitch
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.ValueSlider
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownLight

@Composable
fun LightsCard(title: String, line: Line) {
    val outputs = line.showing.outputs
    var colouring by rememberSaveable { mutableStateOf<String?>(null) }

    Panel(title, outputs.isOld) {
        outputs.lights.forEach { light ->
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                HeldSwitch(light.name, light.isOn, light.switch, line.presses)
                Leds(light)

                if (light.channels.isNotEmpty()) {
                    PressButton(
                        light.coloursLabel,
                        { colouring = light.id },
                        spoken = stringResource(R.string.colours_of, light.coloursLabel, light.name),
                    )
                }
            }
        }
    }

    outputs.lights.find { it.id == colouring }?.let { light -> ColourSheet(light, line) { colouring = null } }
}

@Composable
private fun ColourSheet(light: ShownLight, line: Line, onDone: () -> Unit) {
    Sheet(light.name, onDone) {
        Leds(light)
        light.uneven?.let { Quiet(it) }
        light.switch.refused?.let { Quiet(it) }
        light.channels.forEach { channel ->
            ValueSlider(
                channel.label,
                light.id to channel.channel,
                channel.value,
                channel.shown,
                channel.scale,
                light.switch.refused,
            ) { percent, answered ->
                line.printer.lightWith(light.id, channel.channel, percent)?.let { line.presses.press(it, answered) }
            }
        }
    }
}

@Composable
private fun Leds(light: ShownLight) {
    val paint = LocalPaint.current
    val colours = light.leds.map { colour -> colour?.let { Color(it.toColorInt()) } ?: paint.ground }

    if (colours.isEmpty()) return

    Canvas(Modifier.fillMaxWidth().height(12.dp)) {
        val width = size.width / colours.size

        colours.forEachIndexed { index, colour ->
            drawRect(colour, Offset(index * width, 0f), Size(width, size.height))
        }
        drawRect(paint.border, style = Stroke(1.dp.toPx()))
    }
}
