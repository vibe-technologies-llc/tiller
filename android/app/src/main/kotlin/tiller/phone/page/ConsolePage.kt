package tiller.phone.page

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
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
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import tiller.phone.R
import tiller.phone.part.Empty
import tiller.phone.part.Field
import tiller.phone.part.GlyphButton
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SwitchRow
import tiller.phone.printer.CommandDraft
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.Pressed
import uniffi.tiller_mobile.ShownCompletion
import uniffi.tiller_mobile.ShownConsole
import uniffi.tiller_mobile.ShownInk
import uniffi.tiller_mobile.ShownKind
import uniffi.tiller_mobile.ShownLine

private val CRAMPED = 240.dp
private val ROOM_FOR_LINES = 96.dp
private val ROOM_FOR_ONE_LINE = 480.dp

@Composable
fun ConsolePage(line: Line) {
    val console = line.showing.console
    val paint = LocalPaint.current
    val typed = rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue()) }
    val draft = remember(line) { CommandDraft(line.printer.commandLine(), typed) }
    var isFiltering by rememberSaveable { mutableStateOf(false) }

    DisposableEffect(draft) { onDispose { draft.close() } }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val isCramped = maxHeight < CRAMPED
        val hasRoomForLines = maxHeight >= ROOM_FOR_LINES
        val isInTheLine = isCramped && maxWidth >= ROOM_FOR_ONE_LINE
        val gap = if (isCramped) 4.dp else 8.dp
        val verticalPadding =
            when {
                !hasRoomForLines -> 0.dp
                isCramped -> 4.dp
                else -> 12.dp
            }

        Column(
            Modifier.fillMaxSize().padding(horizontal = if (isCramped) 4.dp else 12.dp, vertical = verticalPadding),
            Arrangement.spacedBy(if (hasRoomForLines) gap else 0.dp),
        ) {
            if (!isCramped) {
                FiltersButton(console, Modifier.align(Alignment.End)) { isFiltering = true }
            }

            Surface(
                if (hasRoomForLines) Modifier.weight(1f).fillMaxWidth() else Modifier.height(0.dp),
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

            Column {
                if (!isInTheLine) {
                    val under = if (draft.shown.completions.isEmpty()) 0.dp else gap

                    Suggestions(draft, !isCramped, Modifier.fillMaxWidth().padding(bottom = under))
                }

                CommandLine(line, draft, console.refused) {
                    if (isInTheLine && draft.shown.completions.isNotEmpty()) {
                        Suggestions(draft, false, Modifier.weight(1f).padding(start = 8.dp))
                    }
                }
            }
        }
    }

    if (isFiltering) {
        FiltersSheet(line, console) { isFiltering = false }
    }
}

@Composable
private fun FiltersButton(console: ShownConsole, modifier: Modifier, onPress: () -> Unit) {
    val count = console.filters.count { it.isOn }
    val label = if (count == 0) console.filtersTitle else stringResource(R.string.filters_marked, console.filtersTitle, count)
    val spoken = if (count == 0) console.filtersTitle else stringResource(R.string.filters_on, console.filtersTitle, count)

    PressButton(label, onPress, modifier, if (count == 0) Look.PLAIN else Look.PRIMARY, spoken)
}

@Composable
private fun FiltersSheet(line: Line, console: ShownConsole, onDone: () -> Unit) {
    Sheet(console.filtersTitle, onDone) {
        console.filters.forEach { filter ->
            Column {
                SwitchRow(filter.label, filter.isOn) { line.printer.turnConsoleFilter(filter.filter, it) }
                filter.about?.let { Quiet(it) }
            }
        }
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
private fun Suggestions(draft: CommandDraft, hasWords: Boolean, modifier: Modifier) {
    val shown = draft.shown
    val row = rememberLazyListState()
    val words = shown.spoken ?: shown.suggestionsLabel

    LaunchedEffect(shown.completions, shown.reached) { row.scrollToItem(shown.reached?.toInt() ?: 0) }

    LazyRow(
        modifier.semantics {
            contentDescription = words
            liveRegion = LiveRegionMode.Polite
        },
        row,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        itemsIndexed(shown.completions) { index, completion ->
            Suggestion(completion, index == shown.reached?.toInt(), hasWords) { draft.take(index) }
        }
    }
}

@Composable
private fun Suggestion(completion: ShownCompletion, isReached: Boolean, hasWords: Boolean, onTake: () -> Unit) {
    val paint = LocalPaint.current
    val name = buildAnnotatedString {
        append(completion.before)
        withStyle(SpanStyle(color = paint.accent, fontWeight = FontWeight.Bold)) { append(completion.found) }
        append(completion.after)
    }

    Surface(
        onTake,
        Modifier.heightIn(min = 48.dp).widthIn(min = 48.dp, max = 320.dp).semantics { selected = isReached },
        shape = MaterialTheme.shapes.small,
        color = paint.raised,
        contentColor = paint.text,
        border = BorderStroke(1.dp, if (isReached) paint.accent else paint.border),
    ) {
        Column(Modifier.padding(horizontal = 12.dp, vertical = 4.dp), Arrangement.Center) {
            Text(name, maxLines = 1, overflow = TextOverflow.Ellipsis, style = Figures)

            if (hasWords && completion.words.isNotEmpty()) {
                Text(
                    completion.words,
                    color = paint.muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

@Composable
private fun CommandLine(
    line: Line,
    draft: CommandDraft,
    refused: String?,
    besideTheField: @Composable RowScope.() -> Unit,
) {
    val deliver = { script: String? ->
        val kept = draft.value.text

        script?.let {
            line.send(it) { answer ->
                if (answer is Pressed.Sent) {
                    draft.sent(kept)
                }
            }
        }
        Unit
    }

    Row(verticalAlignment = Alignment.CenterVertically) {
        GlyphButton(R.drawable.icon_up, stringResource(R.string.older_command), draft::older)
        GlyphButton(R.drawable.icon_down, stringResource(R.string.newer_command), draft::newer)
        Field(
            draft.shown.label,
            draft.value,
            draft::type,
            Modifier.weight(1f).onPreviewKeyEvent { walk(draft, it) },
            example = draft.shown.placeholder,
            style = Figures,
            enter = ImeAction.Send,
            onEnter = { deliver(draft.enter()) },
        )
        besideTheField()
        PressButton(
            draft.shown.sendLabel,
            { deliver(draft.send()) },
            Modifier.padding(start = 8.dp),
            Look.PRIMARY,
            refused = refused,
        )
    }
}

private fun walk(draft: CommandDraft, event: KeyEvent): Boolean {
    val step =
        when (event.key) {
            Key.DirectionUp -> draft::older
            Key.DirectionDown -> draft::newer
            else -> return false
        }

    if (event.type == KeyEventType.KeyDown) {
        step()
    }

    return true
}
