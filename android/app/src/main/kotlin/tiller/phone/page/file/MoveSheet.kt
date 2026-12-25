package tiller.phone.page.file

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import tiller.phone.R
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet

@Composable
fun MoveSheet(title: String, items: List<String>, from: String, line: Line, onDone: () -> Unit) {
    var place by rememberSaveable { mutableStateOf(from) }

    val choice =
        remember(place, items, line.showing.filesHeard, line.showing.standing, line.showing.job) {
            line.printer.folderChoice(place, items)
        }

    LaunchedEffect(line, place) { line.ask { line.printer.lookIntoFolder(place, false) } }

    Sheet(title, onDone) {
        Quiet(choice.title)

        choice.above?.let { above ->
            PressButton("↑ ${above.name}", { place = above.path }, Modifier.fillMaxWidth(), Look.BARE, above.name)
        }
        choice.folders.forEach { folder ->
            PressButton(folder.name, { place = folder.path }, Modifier.fillMaxWidth())
        }

        if (choice.words.isNotEmpty()) {
            Quiet(choice.words)
        }

        PressButton(
            choice.go.label,
            {
                line.presses.press(choice.go.action)

                if (choice.go.refused == null) {
                    onDone()
                }
            },
            Modifier.fillMaxWidth(),
            Look.PRIMARY,
            refused = choice.go.refused,
        )
        choice.go.refused?.let { Quiet(it) }
        PressButton(stringResource(R.string.cancel), onDone, Modifier.fillMaxWidth())
    }
}
