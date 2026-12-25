package tiller.phone.page.card

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Choice
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.printer.Presses
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAxis
import uniffi.tiller_mobile.ShownAxis
import uniffi.tiller_mobile.ShownStride
import uniffi.tiller_mobile.ShownStrides

@Composable
fun MoveCard(title: String, line: Line) {
    val movement = line.showing.movement
    val (upAndDown, across) = movement.axes.partition { it.axis == PrinterAxis.Z }

    Panel(title, movement.isOld) {
        listOf(across, upAndDown).filter(List<ShownAxis>::isNotEmpty).forEach { axes ->
            var chosen by chosenOf(axes.first().strides)

            SizeOfAStep(axes.first().strides, chosen) { chosen = it }
            axes.forEach { AxisRow(it, it.strides.all[chosen], line.presses) }
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Quiet(movement.readinessToMove, Modifier.weight(1f))
            ActionButton(movement.homeAll, line.presses)
        }
    }
}

@Composable
fun chosenOf(strides: ShownStrides) = rememberSaveable { mutableIntStateOf(strides.usual.toInt()) }

@Composable
fun SizeOfAStep(strides: ShownStrides, chosen: Int, onChoose: (Int) -> Unit) =
    Choice(strides.label, strides.all.map(ShownStride::shown), chosen, onChoose)

@Composable
fun BothWays(stride: ShownStride, presses: Presses, modifier: Modifier = Modifier) {
    listOf(stride.back, stride.forth).forEach { step ->
        ActionButton(step.button, presses, modifier, label = step.shown, spoken = step.spoken)
    }
}

@Composable
private fun AxisRow(axis: ShownAxis, stride: ShownStride, presses: Presses) {
    val paint = LocalPaint.current

    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
        Text(axis.name, Modifier.widthIn(min = 14.dp), color = paint.muted)
        Text(axis.position, Modifier.weight(1f), color = if (axis.isHomed) paint.text else paint.muted, style = Figures)
        BothWays(stride, presses)
        ActionButton(axis.home, presses, label = stringResource(R.string.home))
    }
}
