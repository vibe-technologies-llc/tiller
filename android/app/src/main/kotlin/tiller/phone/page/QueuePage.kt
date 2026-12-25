package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Empty
import tiller.phone.part.Facts
import tiller.phone.part.Look
import tiller.phone.part.PictureOfPrint
import tiller.phone.part.PictureRow
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SheetButton
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterQueueWork
import uniffi.tiller_mobile.ShownBlank
import uniffi.tiller_mobile.ShownQueueHead
import uniffi.tiller_mobile.ShownQueued

private const val ROWS_BEFORE_MORE = 10

@Composable
fun QueuePage(line: Line) {
    val queue = line.showing.queue
    var openId by rememberSaveable { mutableStateOf<String?>(null) }

    LaunchedEffect(line) { line.ask(line.printer::readQueue) }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 16.dp)) {
        queue.head?.let { head -> item(key = "head") { Head(head, line) } }
        queue.blank?.let { blank -> item(key = "blank") { NoQueue(blank, line) } }
        itemsIndexed(queue.rows, key = { _, row -> row.id }) { index, row ->
            if (index + ROWS_BEFORE_MORE >= queue.rows.size) {
                LaunchedEffect(queue.rows.size) { line.showing.showMoreQueued() }
            }

            Queued(row, line) { openId = row.id }
            HorizontalDivider(color = LocalPaint.current.border)
        }
    }

    queue.rows.find { it.id == openId }?.let { row -> QueuedSheet(row, line) { openId = null } }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Head(head: ShownQueueHead, line: Line) {
    Column(Modifier.padding(16.dp), Arrangement.spacedBy(8.dp)) {
        StateWords(head.headline, head.tone)
        head.why?.let { Quiet(it) }
        Text(head.words)
        Facts(head.facts)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val starts = head.button.action == PrinterAction.Queue(PrinterQueueWork.Start)

            ActionButton(head.button, line.presses, look = if (starts) Look.PRIMARY else Look.PLAIN)
            ActionButton(head.clearing, line.presses)
        }
    }
    HorizontalDivider(color = LocalPaint.current.border)
}

@Composable
private fun Queued(row: ShownQueued, line: Line, onOpen: () -> Unit) {
    PictureRow(row.picture, line.pictures, row.spoken, onOpen) {
        Text(row.name, maxLines = 2, overflow = TextOverflow.Ellipsis)
        listOf(row.facts, row.place).filter(String::isNotEmpty).forEach { Quiet(it) }
    }
}

@Composable
private fun QueuedSheet(row: ShownQueued, line: Line, onDone: () -> Unit) {
    Sheet(row.name, onDone) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            PictureOfPrint(row.picture, line.pictures, 72.dp)
            Column(Modifier.weight(1f)) {
                listOf(row.facts, row.place).filter(String::isNotEmpty).forEach { Quiet(it) }
            }
        }

        row.deeds.forEach { deed ->
            deed.button?.let { button ->
                val takesOut = (button.action as? PrinterAction.Queue)?.work is PrinterQueueWork.Remove

                SheetButton(button, line.presses, onDone, if (takesOut) Look.DANGER else Look.PLAIN)
            }
        }
    }
}

@Composable
private fun NoQueue(blank: ShownBlank, line: Line) {
    Empty(R.drawable.icon_queue, blank.title, blank.words) {
        if (blank.canTryAgain) {
            PressButton(stringResource(R.string.try_again), { line.ask(line.printer::readQueueAgain) })
        }
    }
}
