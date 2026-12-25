package tiller.phone.part

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import tiller.phone.printer.Presses
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownDial
import uniffi.tiller_mobile.showNumber
import uniffi.tiller_mobile.stepNumber

private const val ONTO_THE_NEAREST_STEP = 0.0

@Composable
fun DialSlider(name: String, dial: ShownDial, presses: Presses, aside: String? = null) {
    val paint = LocalPaint.current
    var held by remember(dial.control) { mutableStateOf<Double?>(null) }

    val value = held ?: dial.value
    val shown = held?.let { showNumber(dial.scale, it) } ?: dial.shown
    val spoken = dial.refused?.let { "$shown. $it" } ?: shown
    val range = dial.scale.lowest.toFloat()..dial.scale.highest.toFloat()

    val slider = remember(range) { SliderState(value.toFloat(), trackRange = range) }

    slider.value = value.toFloat()

    Column {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(name, Modifier.weight(1f))
            aside?.let { Quiet("$it  ") }
            Text(shown, style = Figures)
        }
        Slider(
            state = slider,
            onValueChange = { held = stepNumber(dial.scale, it.toDouble(), ONTO_THE_NEAREST_STEP) },
            modifier =
                Modifier.semantics {
                    contentDescription = name
                    stateDescription = spoken
                },
            enabled = dial.refused == null,
            onValueChangeFinished = {
                held?.let { presses.press(PrinterAction.Tune(dial.control, it)) { held = null } }
            },
            colors =
                SliderDefaults.colors(
                    thumbColor = paint.accent,
                    activeTrackColor = paint.accent,
                    inactiveTrackColor = paint.border,
                    disabledThumbColor = paint.muted,
                    disabledActiveTrackColor = paint.muted,
                    disabledInactiveTrackColor = paint.border,
                ),
        )
    }
}
