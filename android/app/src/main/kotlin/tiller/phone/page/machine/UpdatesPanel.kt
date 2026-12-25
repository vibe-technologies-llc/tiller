package tiller.phone.page.machine

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SheetButton
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterUpdateDeed
import uniffi.tiller_mobile.ShownButton
import uniffi.tiller_mobile.ShownProgram
import uniffi.tiller_mobile.ShownUpdateRun
import uniffi.tiller_mobile.ShownUpdates

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun UpdatesPanel(updates: ShownUpdates, line: Line) {
    var openName by rememberSaveable { mutableStateOf<String?>(null) }

    Panel(stringResource(R.string.updates)) {
        updates.run?.let { Run(it) }
        updates.blank?.let { blank ->
            Text(blank.title)
            Quiet(blank.words)

            if (blank.canTryAgain) {
                PressButton(stringResource(R.string.try_again), { line.ask(line.printer::readUpdatesAgain) })
            }
        }
        updates.head?.let { head ->
            StateWords(head.headline, head.tone)
            Quiet(head.words)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                head.buttons.forEach { ActionButton(it, line.presses) }
            }
        }
        updates.rows.forEach { program ->
            HorizontalDivider(color = LocalPaint.current.border)
            OpenRow({ openName = program.name }) {
                Text(program.title)
                Quiet(program.versions)
                StateWords(program.headline, program.tone)
            }
        }
    }

    updates.rows.find { it.name == openName }?.let { program -> ProgramSheet(program, line) { openName = null } }
}

@Composable
private fun Run(run: ShownUpdateRun) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        StateWords(run.headline, run.tone)

        if (run.words.isNotEmpty()) {
            Text(run.words)
        }

        run.earlier?.let { Quiet(it) }
        run.lines.forEach { Text(it, style = MaterialTheme.typography.bodySmall.merge(Figures)) }
    }
}

@Composable
private fun ProgramSheet(program: ShownProgram, line: Line, onDone: () -> Unit) {
    Sheet(program.title, onDone) {
        StateWords(program.headline, program.tone)
        Quiet(program.versions)
        program.words.forEach { Text(it) }
        program.commits.forEach { commit ->
            Column {
                Text("${commit.sign} ${commit.subject}", style = MaterialTheme.typography.bodyMedium)
                Quiet(listOfNotNull(commit.about, commit.tag).filter(String::isNotEmpty).joinToString(" · "))
            }
        }
        program.more?.let { Quiet(it) }
        program.packages?.let { Quiet(it) }
        program.buttons.forEach { button ->
            SheetButton(button, line.presses, onDone, lookOf(button))
        }
    }
}

private fun lookOf(button: ShownButton): Look {
    val deed = (button.action as? PrinterAction.Update)?.deed
    val losesWork = deed is PrinterUpdateDeed.Recover && deed.isHard

    return if (losesWork) Look.DANGER else Look.PLAIN
}
