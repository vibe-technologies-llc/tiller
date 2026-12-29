package tiller.phone.page

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.page.history.ImportSheet
import tiller.phone.page.history.PrintSheet
import tiller.phone.part.Empty
import tiller.phone.part.PictureRow
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownBlank
import uniffi.tiller_mobile.ShownPastPrint

private const val ROWS_BEFORE_MORE = 10

@Composable
fun HistoryPage(line: Line) {
    val history = line.showing.history
    var openId by rememberSaveable { mutableStateOf<String?>(null) }

    var isImporting by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(line) { read(line) }
    LaunchedEffect(line, openId) {
        val id = openId

        line.ask { if (id == null) line.printer.closePrint() else line.printer.openPrint(id) }
    }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 16.dp)) {
        history.importLabel?.let { label ->
            item(key = "import") {
                PressButton(label, { isImporting = true }, Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp))
            }
        }
        when (val blank = history.blank) {
            null -> item(key = "words") { Quiet(history.words, Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) }
            else -> item(key = "blank") { NoPrints(blank, line) }
        }
        itemsIndexed(history.rows, key = { _, print -> print.id }) { index, print ->
            if (index + ROWS_BEFORE_MORE >= history.rows.size) {
                LaunchedEffect(history.rows.size, history.isWhole) {
                    line.showing.showMorePrints()?.let { wanted -> line.ask { line.printer.readHistory(wanted) } }
                }
            }

            PastPrint(print, line) { openId = print.id }
            HorizontalDivider(color = LocalPaint.current.border)
        }
    }

    openId?.let { id -> PrintSheet(id, line) { openId = null } }

    if (isImporting) {
        ImportSheet(line) { isImporting = false }
    }
}

private fun read(line: Line) {
    val wanted = line.showing.printsWanted

    line.ask { line.printer.readHistory(wanted) }
}

@Composable
private fun PastPrint(print: ShownPastPrint, line: Line, onOpen: () -> Unit) {
    val paint = LocalPaint.current

    PictureRow(print.picture, line.pictures, print.spoken, onOpen) {
        Text(
            print.name,
            color = if (print.isUnderWay) paint.accent else paint.text,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        StateWords(print.outcome, print.tone)
        Quiet(together(print.`when`, print.howLong))
        Quiet(together(print.length, print.weight))
    }
}

private fun together(vararg words: String) = words.filter(String::isNotEmpty).joinToString(" · ")

@Composable
private fun NoPrints(blank: ShownBlank, line: Line) {
    Empty(R.drawable.icon_history, blank.title, blank.words) {
        if (blank.canTryAgain) {
            PressButton(stringResource(R.string.try_again), { line.ask(line.printer::readHistoryAgain) })
        }
    }
}
