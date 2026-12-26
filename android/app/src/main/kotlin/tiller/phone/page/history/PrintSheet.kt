package tiller.phone.page.history

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Facts
import tiller.phone.part.Look
import tiller.phone.part.PictureOfPrint
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SheetButton
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.shell.LocalGoTo
import tiller.phone.shell.PageHere
import tiller.phone.shell.Sheet
import uniffi.tiller_mobile.ShownAboutPrint

@Composable
fun PrintSheet(id: String, line: Line, onDone: () -> Unit) {
    val details = line.showing.printDetails
    val about = details?.print?.takeIf { it.id == id }
    val name = about?.name ?: line.showing.history.rows.find { it.id == id }?.name.orEmpty()

    Sheet(name, onDone) {
        if (about != null) {
            About(about, line, onDone)
            return@Sheet
        }

        details?.blank?.let { blank ->
            Text(blank.title)
            Quiet(blank.words)

            if (blank.canTryAgain) {
                PressButton(stringResource(R.string.try_again), { line.ask(line.printer::readHistoryAgain) })
            }
        }
    }
}

@Composable
private fun About(about: ShownAboutPrint, line: Line, onDone: () -> Unit) {
    val goTo = LocalGoTo.current

    PictureOfPrint(about.picture, line.pictures, 120.dp)
    StateWords(about.headline, about.tone)

    if (about.why.isNotEmpty()) {
        Quiet(about.why)
    }

    about.again?.let { SheetButton(it, line.presses, onDone, Look.PRIMARY) }
    about.notAgain?.let { Quiet(it) }
    about.viewing?.let { path ->
        PressButton(
            about.viewLabel,
            {
                line.viewToolpaths(path)
                onDone()
                goTo(PageHere.VIEWER)
            },
            Modifier.fillMaxWidth(),
        )
    }

    about.sections.forEach { section ->
        Text(section.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall)
        Facts(section.facts)
    }

    about.delete?.let { SheetButton(it, line.presses, onDone, Look.DANGER) }
}
