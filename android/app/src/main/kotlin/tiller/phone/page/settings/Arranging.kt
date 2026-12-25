package tiller.phone.page.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import tiller.phone.part.ActionButton
import tiller.phone.part.Choice
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import tiller.phone.theme.Words
import uniffi.tiller_mobile.ShownArrangedCard
import uniffi.tiller_mobile.ShownArrangedColumn

@Composable
fun ArrangingSection(line: Line) {
    val arranging = line.showing.arranging

    Quiet(arranging.about)
    arranging.refused?.let { Quiet(it) }
    ArrangedColumn(arranging.first, line)
    ArrangedColumn(arranging.second, line)
    Choice(
        arranging.widthLabel,
        arranging.widths.map { it.label },
        arranging.widths.indexOfFirst { it.isOn },
        { line.presses.press(arranging.widths[it].choose.action) },
        style = Words.bodyMedium,
    )
    ActionButton(arranging.asUsual, line.presses)
}

@Composable
private fun ArrangedColumn(column: ShownArrangedColumn, line: Line) {
    Panel(column.title) {
        if (column.rows.isEmpty()) {
            Quiet(column.emptyWords)
        }

        column.rows.forEachIndexed { index, card ->
            if (index > 0) {
                HorizontalDivider(color = LocalPaint.current.border)
            }

            Card(card, line)
        }
    }
}

@Composable
private fun Card(card: ShownArrangedCard, line: Line) {
    val paint = LocalPaint.current

    Column {
        Text(
            card.title,
            Modifier.semantics { contentDescription = card.spoken },
            color = if (card.isHidden) paint.muted else paint.text,
        )
        card.note?.let { Quiet(it) }
        Deeds {
            listOf(card.up, card.down, card.across, card.showOrHide).forEach {
                ActionButton(it, line.presses, spoken = spokenOf(it.label, card.title))
            }
        }
    }
}
