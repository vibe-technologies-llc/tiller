package tiller.phone.page.viewer

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.graphics.toColorInt
import tiller.phone.R
import tiller.phone.part.Choice
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SwitchRow
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.Figures
import uniffi.tiller_mobile.ShownLegendEntry
import uniffi.tiller_mobile.ShownOpenFile

private const val FAINT = 0.4f

@Composable
fun OptionsSheet(open: ShownOpenFile, line: Line, onDone: () -> Unit) {
    val isOneAlone = open.legend.any { !it.isShown }

    Sheet(stringResource(R.string.view_options), onDone) {
        Choice(open.face.label, open.face.options, open.face.chosen.toInt(), { line.printer.viewerFace(it.toUInt()) })
        Choice(
            open.colouring.label,
            open.colouring.options,
            open.colouring.chosen.toInt(),
            { line.printer.viewerColourBy(it.toUInt()) },
        )
        Column(Modifier.fillMaxWidth()) {
            open.legend.forEachIndexed { index, entry ->
                Entry(entry, isOneAlone && entry.isShown) { line.printer.viewerShowAlone(index.toUInt()) }
            }
        }
        Quiet(open.showAloneHint)
        SwitchRow(open.movesLabel, open.showsMoves) { line.printer.viewerShowMoves(it) }
        PressButton(stringResource(R.string.close), onDone, Modifier.fillMaxWidth())
    }
}

@Composable
private fun Entry(entry: ShownLegendEntry, isAlone: Boolean, onPress: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .heightIn(min = 48.dp)
            .selectable(isAlone, role = Role.Button, onClick = onPress)
            .alpha(if (entry.isShown) 1f else FAINT),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Box(Modifier.size(14.dp).background(Color(entry.colour.toColorInt()), CircleShape))
        Text(entry.name, Modifier.weight(1f))
        Text(entry.share, style = Figures)
    }
}
