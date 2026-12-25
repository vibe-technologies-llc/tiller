package tiller.phone.page.viewer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import tiller.phone.R
import tiller.phone.part.GlyphButton
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SwitchRow
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterViewerStep
import uniffi.tiller_mobile.ShownOpenFile
import uniffi.tiller_mobile.ShownViewerPage
import uniffi.tiller_mobile.ShownViewerStep

private const val REFUSED = 0.45f

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Controls(open: ShownOpenFile, viewed: ShownViewerPage, line: Line, onOptions: () -> Unit) {
    val (ofLayers, others) =
        open.steps.partition {
            it.step == PrinterViewerStep.LAYER_UP || it.step == PrinterViewerStep.LAYER_DOWN
        }

    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        LayerSlider(open, viewed, ofLayers, line)
        Text(open.layer, style = Figures)
        open.printed?.let { Quiet(it) }

        if (open.canFollow) {
            SwitchRow(open.followLabel, open.follows) { line.printer.viewerFollow(it) }
        }

        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            others.forEach { step -> PressButton(step.label, { line.printer.viewerStep(step.step) }) }
        }

        PressButton(stringResource(R.string.view_options), onOptions, Modifier.fillMaxWidth())

        open.notes.forEach { Quiet(it) }
        open.offers.forEach { offer -> Offer(offer, line) }
    }
}

@Composable
private fun LayerSlider(open: ShownOpenFile, viewed: ShownViewerPage, steps: List<ShownViewerStep>, line: Line) {
    val paint = LocalPaint.current
    var held by remember(viewed.path) { mutableStateOf<Int?>(null) }
    val top = (viewed.layers.toInt() - 1).coerceAtLeast(0)
    val layer = held ?: viewed.layerNumber.toInt()
    val name = stringResource(R.string.layer)

    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        steps.find { it.step == PrinterViewerStep.LAYER_DOWN }?.let { LayerButton(R.drawable.icon_minus, it, line) }
        Slider(
            value = layer.toFloat(),
            onValueChange = {
                val chosen = it.roundToInt()

                if (chosen != held) {
                    held = chosen
                    line.printer.viewerGoToLayer(chosen.toUInt())
                }
            },
            modifier =
                Modifier.weight(1f).semantics {
                    contentDescription = name
                    stateDescription = open.layer
                },
            enabled = top > 0,
            onValueChangeFinished = { held = null },
            valueRange = 0f..top.coerceAtLeast(1).toFloat(),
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
        steps.find { it.step == PrinterViewerStep.LAYER_UP }?.let { LayerButton(R.drawable.icon_plus, it, line) }
    }
}

@Composable
private fun LayerButton(icon: Int, step: ShownViewerStep, line: Line) {
    val refused = step.refused
    val spoken = if (refused == null) step.label else "${step.label}. $refused"

    GlyphButton(icon, spoken, { line.printer.viewerStep(step.step) }, Modifier.alpha(if (refused == null) 1f else REFUSED))
}
