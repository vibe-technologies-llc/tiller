package tiller.phone.part

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import androidx.compose.ui.unit.dp
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownScale
import uniffi.tiller_mobile.showNumber
import uniffi.tiller_mobile.stepNumber

private const val ONTO_THE_NEAREST_STEP = 0.0

@Composable
fun ValueSlider(
    name: String,
    holds: Any,
    reported: Double,
    reportedShown: String,
    scale: ShownScale,
    refused: String?,
    aside: String? = null,
    isHeaded: Boolean = true,
    onHeld: (Double?) -> Unit = {},
    send: (Double, () -> Unit) -> Unit,
) {
    val paint = LocalPaint.current
    var held by remember(holds) { mutableStateOf<Double?>(null) }

    val value = held ?: reported
    val shown = held?.let { showNumber(scale, it) } ?: reportedShown
    val spoken = refused?.let { "$shown. $it" } ?: shown
    val range = scale.lowest.toFloat()..scale.highest.toFloat()

    val slider = remember(range) { SliderState(value.toFloat(), trackRange = range) }

    slider.value = value.toFloat()

    Column {
        if (isHeaded) {
            LabeledRow(
                leading = { Text(name) },
                trailing = {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        aside?.let { Quiet(it, softWrap = false) }
                        Text(shown, style = Figures, softWrap = false)
                    }
                },
            )
        }
        Slider(
            state = slider,
            onValueChange = {
                held = stepNumber(scale, it.toDouble(), ONTO_THE_NEAREST_STEP)
                onHeld(held)
            },
            modifier =
                Modifier.semantics {
                    contentDescription = name
                    stateDescription = spoken
                },
            enabled = refused == null,
            onValueChangeFinished = {
                held?.let {
                    send(it) {
                        held = null
                        onHeld(null)
                    }
                }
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
