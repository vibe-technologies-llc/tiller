package tiller.phone.page.card

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.TypedDialSlider
import tiller.phone.printer.Line
import tiller.phone.printer.Presses
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownMovement
import uniffi.tiller_mobile.ShownStrides
import uniffi.tiller_mobile.StrideKind

@Composable
fun ExtrudeAndTuneCard(title: String, line: Line) {
    val movement = line.showing.movement
    val paint = LocalPaint.current

    Panel(title, movement.isOld) {
        movement.refused?.let { Quiet(it) }

        Steps(movement.filament, StrideKind.FILAMENT, line)

        if (movement.refused == null) {
            Quiet(movement.readinessToExtrude)
        }

        HorizontalDivider(color = paint.border)
        ZOffset(movement, line.presses)
        Steps(movement.offset, StrideKind.Z_OFFSET, line)

        HorizontalDivider(color = paint.border)
        TypedDialSlider(stringResource(R.string.speed), movement.speed, line.presses)
        TypedDialSlider(stringResource(R.string.flow), movement.flow, line.presses)
    }
}

@Composable
private fun Steps(strides: ShownStrides, kind: StrideKind, line: Line) {
    val movement = line.showing.movement

    var typed by rememberSaveable { mutableStateOf(usualSizeOf(strides)) }
    val entered = remember(typed, movement) { line.printer.chosenStride(kind, typed) }

    SizeOfAStep(strides, typed, entered) { typed = it }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        BothWays(entered.stride, line.presses, Modifier.weight(1f))
    }
}

@Composable
private fun ZOffset(movement: ShownMovement, presses: Presses) {
    FlowRow(Modifier.fillMaxWidth(), itemVerticalAlignment = Alignment.CenterVertically) {
        FlowRow(
            Modifier.weight(1f),
            Arrangement.spacedBy(8.dp),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(R.string.z_offset),
                Modifier.weight(1f),
                style = MaterialTheme.typography.titleSmall,
                softWrap = false,
            )
            Text(movement.zOffset, style = Figures, softWrap = false)
        }
        FlowRow {
            ActionButton(
                movement.clearZOffset,
                presses,
                label = stringResource(R.string.clear),
                look = Look.BARE,
                spoken = stringResource(R.string.clear_the_offset),
            )
            movement.keepZOffset?.let {
                ActionButton(
                    it,
                    presses,
                    label = stringResource(R.string.keep),
                    look = Look.BARE,
                    spoken = stringResource(R.string.keep_the_offset),
                )
            }
        }
    }
}
