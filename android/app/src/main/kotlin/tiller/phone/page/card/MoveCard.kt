package tiller.phone.page.card

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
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
import tiller.phone.part.ActionButton
import tiller.phone.part.Choice
import tiller.phone.part.Field
import tiller.phone.part.LabeledRow
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.printer.Presses
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAxis
import uniffi.tiller_mobile.ShownAxis
import uniffi.tiller_mobile.ShownChosenStride
import uniffi.tiller_mobile.ShownStride
import uniffi.tiller_mobile.ShownStrides
import uniffi.tiller_mobile.StrideKind

@Composable
fun MoveCard(title: String, line: Line) {
    val movement = line.showing.movement
    val (upAndDown, across) = movement.axes.partition { it.axis == PrinterAxis.Z }

    Panel(title, movement.isOld) {
        listOf(across, upAndDown).filter(List<ShownAxis>::isNotEmpty).forEach { axes ->
            val strides = axes.first().strides

            var typed by rememberSaveable { mutableStateOf(usualSizeOf(strides)) }
            val entered = axes.map { remember(typed, movement) { line.printer.chosenStride(strideOf(it.axis), typed) } }

            SizeOfAStep(strides, typed, entered.first()) { typed = it }
            axes.zip(entered).forEach { (axis, chosen) -> AxisRow(axis, chosen.stride, line.presses) }
        }

        LabeledRow(
            leading = { Quiet(movement.readinessToMove) },
            trailing = { ActionButton(movement.homeAll, line.presses) },
        )
    }
}

fun usualSizeOf(strides: ShownStrides) = strides.all[strides.usual.toInt()].shown

private fun strideOf(axis: PrinterAxis) =
    when (axis) {
        PrinterAxis.X -> StrideKind.X
        PrinterAxis.Y -> StrideKind.Y
        PrinterAxis.Z -> StrideKind.Z
    }

@Composable
fun SizeOfAStep(strides: ShownStrides, typed: String, entered: ShownChosenStride, onType: (String) -> Unit) {
    val focus = LocalFocusManager.current

    Field(
        strides.label,
        typed,
        onType,
        problem = entered.problem,
        style = Figures,
        keyboard = KeyboardType.Decimal,
        onEnter = { focus.clearFocus() },
    )
    Choice(
        strides.label,
        strides.all.map(ShownStride::shown),
        entered.ready?.toInt() ?: -1,
        { onType(strides.all[it].shown) },
        isNamed = false,
        keepsWhole = true,
    )
}

@Composable
fun BothWays(stride: ShownStride, presses: Presses, modifier: Modifier = Modifier) {
    listOf(stride.back, stride.forth).forEach { step ->
        ActionButton(step.button, presses, modifier, label = step.shown, spoken = step.spoken)
    }
}

@Composable
private fun AxisRow(axis: ShownAxis, stride: ShownStride, presses: Presses) {
    val paint = LocalPaint.current

    FlowRow(
        Modifier.fillMaxWidth(),
        Arrangement.spacedBy(6.dp),
        Arrangement.spacedBy(6.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Row(Modifier.weight(1f), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
            Text(axis.name, Modifier.widthIn(min = 14.dp), color = paint.muted)
            Text(
                axis.position,
                color = if (axis.isHomed) paint.text else paint.muted,
                style = Figures,
                softWrap = false,
            )
        }
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            BothWays(stride, presses)
            ActionButton(axis.home, presses, label = stringResource(R.string.home))
        }
    }
}
