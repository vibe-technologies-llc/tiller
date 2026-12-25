package tiller.phone.page

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import tiller.phone.R
import tiller.phone.part.Empty
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.Pressed
import uniffi.tiller_mobile.ShownInk
import uniffi.tiller_mobile.ShownKind
import uniffi.tiller_mobile.ShownLine

@Composable
fun ConsolePage(line: Line) {
    val console = line.showing.console
    val paint = LocalPaint.current

    Column(Modifier.fillMaxSize().padding(12.dp), Arrangement.spacedBy(8.dp)) {
        Surface(
            Modifier.weight(1f).fillMaxWidth(),
            shape = MaterialTheme.shapes.medium,
            color = paint.panel,
            contentColor = paint.text,
            border = BorderStroke(1.dp, paint.border),
        ) {
            when (val blank = console.blank) {
                null -> Lines(console.lines)
                else -> Empty(R.drawable.icon_console, blank.title, blank.words, Modifier.fillMaxSize())
            }
        }
        CommandLine(line, console.refused)
    }
}

@Composable
private fun Lines(lines: List<ShownLine>) {
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val isAtTheEnd by remember { derivedStateOf { list.firstVisibleItemIndex == 0 } }
    var wasAtTheEnd by remember { mutableStateOf(true) }

    LaunchedEffect(list.isScrollInProgress) { wasAtTheEnd = isAtTheEnd }
    LaunchedEffect(lines.lastOrNull()?.id) {
        if (wasAtTheEnd) {
            list.scrollToItem(0)
        }
    }

    Box {
        SelectionContainer {
            LazyColumn(
                Modifier.fillMaxSize(),
                list,
                PaddingValues(12.dp),
                reverseLayout = true,
                verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.Bottom),
            ) {
                items(lines.asReversed(), key = { it.id.toLong() }) { LineOfTheConsole(it) }
            }
        }

        if (!wasAtTheEnd) {
            PressButton(
                stringResource(R.string.newest),
                {
                    wasAtTheEnd = true
                    scope.launch { list.scrollToItem(0) }
                },
                Modifier.align(Alignment.BottomCenter).padding(8.dp),
                Look.PRIMARY,
            )
        }
    }
}

@Composable
private fun LineOfTheConsole(line: ShownLine) {
    val paint = LocalPaint.current
    val mark =
        when (line.kind) {
            ShownKind.COMMAND -> "> "
            ShownKind.ERROR -> "!! "
            ShownKind.RESPONSE,
            ShownKind.ECHO -> ""
        }
    val ink =
        when (line.ink) {
            ShownInk.SENT -> paint.accent
            ShownInk.SAID -> paint.text
            ShownInk.QUIET -> paint.muted
            ShownInk.GOOD -> paint.good
            ShownInk.WARNING -> paint.warning
            ShownInk.DANGER -> paint.danger
        }

    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(line.time, color = paint.muted, style = MaterialTheme.typography.bodySmall.merge(Figures))
        Text(mark + line.text, color = ink, style = MaterialTheme.typography.bodySmall.merge(Figures))
    }
}

@Composable
private fun CommandLine(line: Line, refused: String?) {
    var typed by rememberSaveable { mutableStateOf("") }

    val send = {
        val sent = typed

        if (sent.isNotBlank()) {
            line.send(sent) { answer ->
                if (answer is Pressed.Sent && typed == sent) {
                    typed = ""
                }
            }
        }
    }

    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Field(
            stringResource(R.string.command_example),
            typed,
            { typed = it },
            Modifier.weight(1f),
            style = Figures,
            enter = ImeAction.Send,
            onEnter = send,
        )
        PressButton(stringResource(R.string.send), send, look = Look.PRIMARY, refused = refused)
    }
}
