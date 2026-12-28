package tiller.phone.page.card

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.graphics.toColorInt
import tiller.phone.part.Field
import tiller.phone.part.LabeledRow
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownSpool
import uniffi.tiller_mobile.ShownSpoolChoice

@Composable
fun SpoolCard(line: Line) {
    val card = line.showing.spool ?: return
    val paint = LocalPaint.current
    var isChoosing by rememberSaveable { mutableStateOf(false) }

    Panel(card.title, line.showing.standing.isOld) {
        card.away?.let { Quiet(it) }
        card.spool?.let { spool ->
            SpoolName(spool)
            spool.left?.let { left ->
                Text(left, style = Figures)
                spool.share?.let { share ->
                    LinearProgressIndicator(
                        { share.toFloat() },
                        Modifier.fillMaxWidth().clearAndSetSemantics {},
                        color = paint.accent,
                        trackColor = paint.border,
                        drawStopIndicator = {},
                    )
                }
            }
        }
        card.words?.let { Quiet(it) }
        card.unreported?.let { Quiet(it) }

        if (card.canTryAgain) {
            PressButton(card.tryAgainLabel, { line.ask(line.printer::readSpoolsAgain) }, look = Look.BARE)
        }

        PressButton(
            card.changeLabel,
            {
                line.ask(line.printer::openTheSpoolList)
                isChoosing = true
            },
            spoken = card.changeSpoken,
            refused = card.changeRefused,
        )
    }

    if (isChoosing) {
        SpoolSheet(line) {
            line.ask(line.printer::closeTheSpoolList)
            isChoosing = false
        }
    }
}

@Composable
private fun SpoolSheet(line: Line, onDone: () -> Unit) {
    val choices = line.showing.spoolChoices ?: return
    var typed by rememberSaveable { mutableStateOf(choices.search) }

    Sheet(choices.title, onDone) {
        Field(
            choices.searchLabel,
            typed,
            { text ->
                typed = text
                line.ask { line.printer.searchSpools(text) }
            },
        )
        choices.refused?.let { Quiet(it) }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            choices.rows.forEach { row ->
                SpoolRow(row) {
                    onDone()

                    if (row.chosenLabel == null) {
                        line.presses.press(row.button.action)
                    }
                }
            }
        }
        choices.words?.let { Quiet(it) }

        if (choices.canTryAgain) {
            PressButton(choices.tryAgainLabel, { line.ask(line.printer::readSpoolsAgain) }, look = Look.BARE)
        }
    }
}

@Composable
private fun SpoolRow(row: ShownSpoolChoice, onChoose: () -> Unit) {
    val refused = row.button.refused.takeIf { row.chosenLabel == null }

    LabeledRow(
        leading = {
            Column {
                row.spool?.let { SpoolName(it, it.left) }
                row.noneLabel?.let { Text(it) }
            }
        },
        trailing = {
            row.chosenLabel?.let {
                Text(it, color = LocalPaint.current.accent, style = MaterialTheme.typography.bodySmall, softWrap = false)
            }
        },
        modifier =
            Modifier.heightIn(min = 48.dp)
                .clickable(role = Role.Button, onClick = onChoose)
                .semantics(mergeDescendants = true) { refused?.let { stateDescription = it } },
    )
}

@Composable
private fun SpoolName(spool: ShownSpool, left: String? = null) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Swatch(spool.colours)
        Column {
            Text(spool.title)
            Quiet(spool.about)
            left?.let { Quiet(it) }
        }
    }
}

@Composable
private fun Swatch(colours: List<String>) {
    val paint = LocalPaint.current
    val shape = MaterialTheme.shapes.small

    Row(Modifier.size(24.dp).clip(shape).border(1.dp, paint.border, shape)) {
        colours.forEach { Box(Modifier.weight(1f).fillMaxHeight().background(Color(it.toColorInt()))) }
    }
}
