package tiller.phone.shell

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Glyph
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterPlace
import uniffi.tiller_mobile.ShownHeater
import uniffi.tiller_mobile.stopOf

enum class HeaderShape {
    TALL,
    LOW,
    ONLY_THE_STOP,
}

private val WIDEST_NAME_BESIDE = 200.dp
private val NARROWEST_WITH_HEATERS_BESIDE = 480.dp

private enum class HeaterArrangement {
    WRAPPED,
    SCROLLING,
}

@Composable
fun Header(
    line: Line,
    hasSeveralPrinters: Boolean,
    shape: HeaderShape,
    roomForHeaters: Dp,
    onPrinters: () -> Unit,
) {
    if (shape == HeaderShape.ONLY_THE_STOP) {
        Box(Modifier.padding(horizontal = 12.dp, vertical = 4.dp)) { EmergencyStop(line, hasSeveralPrinters) }
        return
    }

    val heaters = line.showing.temperatures.heaters

    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val heatersBeside = shape == HeaderShape.LOW && maxWidth >= NARROWEST_WITH_HEATERS_BESIDE

        Column(Modifier.fillMaxWidth()) {
            Row(
                Modifier.padding(start = 16.dp, end = 12.dp, top = 8.dp, bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PrinterName(
                    line,
                    if (heatersBeside) Modifier.widthIn(max = WIDEST_NAME_BESIDE) else Modifier.weight(1f),
                    onPrinters,
                )

                if (heatersBeside) {
                    Heaters(heaters, roomForHeaters, Modifier.weight(1f))
                }

                EmergencyStop(line, hasSeveralPrinters)
            }

            if (shape == HeaderShape.TALL && heaters.isNotEmpty()) {
                Heaters(
                    heaters,
                    roomForHeaters,
                    Modifier.fillMaxWidth().padding(start = 16.dp, end = 12.dp, bottom = 8.dp),
                )
            }

            HorizontalDivider(color = LocalPaint.current.border)
        }
    }
}

@Composable
private fun PrinterName(line: Line, modifier: Modifier, onPrinters: () -> Unit) {
    val standing = line.showing.standing
    val allPrinters = stringResource(R.string.all_printers)

    Column(
        modifier
            .heightIn(min = 48.dp)
            .clickable(onClickLabel = allPrinters, onClick = onPrinters),
        Arrangement.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                line.printer.name(),
                Modifier.weight(1f, fill = false),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.titleSmall,
            )
            Glyph(R.drawable.icon_down, size = 16.dp)
        }
        val place = standing.place?.takeIf { line.saved.away != null || it.place == PrinterPlace.AWAY }
        val words =
            place?.let { stringResource(R.string.state_and_place, standing.headline, it.label) } ?: standing.headline

        StateWords(words, standing.tone)
    }
}

@Composable
private fun EmergencyStop(line: Line, hasSeveralPrinters: Boolean) {
    val paint = LocalPaint.current
    val offer = line.showing.standing.emergencyStop
    val isOffered = offer.refused == null
    val label = if (hasSeveralPrinters) stopOf(line.printer.name()) else stringResource(R.string.stop)
    val spoken = if (hasSeveralPrinters) label else offer.label

    Button(
        onClick = line::stop,
        modifier =
            Modifier.heightIn(min = 56.dp).widthIn(min = 104.dp, max = 180.dp).semantics {
                contentDescription = spoken
                offer.refused?.let { stateDescription = it }
            },
        shape = MaterialTheme.shapes.small,
        colors =
            ButtonDefaults.buttonColors(
                containerColor = if (isOffered) paint.danger else Color.Transparent,
                contentColor = if (isOffered) paint.ground else paint.danger,
            ),
        border = BorderStroke(1.dp, if (isOffered) paint.danger else paint.border),
        contentPadding = PaddingValues(horizontal = 14.dp),
    ) {
        Glyph(R.drawable.icon_stop)
        Text(
            label,
            Modifier.padding(start = 8.dp),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.titleSmall,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Heaters(heaters: List<ShownHeater>, roomForHeaters: Dp, modifier: Modifier) {
    if (heaters.isEmpty()) {
        Box(modifier)
        return
    }

    val gap = 24.dp
    val rowGap = 4.dp

    SubcomposeLayout(modifier) { room ->
        val limit = roomForHeaters.roundToPx().coerceAtMost(room.maxHeight)
        val wrapped =
            subcompose(HeaterArrangement.WRAPPED) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(gap),
                        verticalArrangement = Arrangement.spacedBy(rowGap),
                    ) {
                        heaters.forEach { Heater(it) }
                    }
                }
                .single()
                .measure(room.copy(minWidth = 0, minHeight = 0, maxHeight = Constraints.Infinity))

        val placed =
            if (wrapped.height <= limit) {
                wrapped
            } else {
                subcompose(HeaterArrangement.SCROLLING) {
                        Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(gap)) {
                            heaters.forEach { Heater(it) }
                        }
                    }
                    .single()
                    .measure(room.copy(minWidth = 0, minHeight = 0))
            }

        layout(
            placed.width.coerceIn(room.minWidth, room.maxWidth),
            placed.height.coerceIn(room.minHeight, room.maxHeight),
        ) {
            placed.placeRelative(0, 0)
        }
    }
}

@Composable
private fun Heater(heater: ShownHeater) {
    val paint = LocalPaint.current

    Column(Modifier.semantics(mergeDescendants = true) {}) {
        Text(heater.name, color = paint.muted, style = MaterialTheme.typography.labelMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(heater.temperature, color = if (heater.isOn) paint.heat else paint.text, style = Figures)
            Text("/ ${heater.target}", color = paint.muted, style = Figures)
        }
    }
}
