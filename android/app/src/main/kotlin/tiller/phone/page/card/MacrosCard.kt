package tiller.phone.page.card

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.mapSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateMap
import androidx.compose.ui.Alignment
import androidx.compose.ui.res.stringResource
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Field
import tiller.phone.part.GlyphButton
import tiller.phone.part.LabeledRow
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.Figures
import uniffi.tiller_mobile.PrinterMacroField
import uniffi.tiller_mobile.ShownMacro

private val TypedSaver =
    mapSaver<SnapshotStateMap<String, String>>(
        save = { it.toMap() },
        restore = { kept -> mutableStateMapOf(*kept.map { (name, text) -> name to text as String }.toTypedArray()) },
    )

@Composable
fun MacrosCard(title: String, line: Line) {
    val macros = line.showing.macros
    var open by rememberSaveable { mutableStateOf<String?>(null) }

    Panel(title, line.showing.standing.isOld) {
        macros.forEach { known ->
            LabeledRow(
                leading = {
                    Column {
                        Text(known.name, style = Figures)
                        known.description?.let { Quiet(it) }
                    }
                },
                trailing = { MacroDeeds(known, line) { open = known.name } },
            )
        }
    }

    macros.find { it.name == open }?.let { known -> MacroSheet(known, line) { open = null } }
}

@Composable
private fun MacroDeeds(known: ShownMacro, line: Line, onOpen: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (known.parameters.isNotEmpty()) {
            GlyphButton(R.drawable.icon_settings, stringResource(R.string.parameters_of_macro, known.name), onOpen)
        }

        ActionButton(
            known.run,
            line.presses,
            label = stringResource(R.string.run),
            spoken = stringResource(R.string.run_macro, known.name),
        )
    }
}

@Composable
private fun MacroSheet(known: ShownMacro, line: Line, onDone: () -> Unit) {
    val typed = rememberSaveable(known.name, saver = TypedSaver) { mutableStateMapOf() }
    val run = line.printer.runOfMacro(known.name, typed.map { (name, text) -> PrinterMacroField(name, text) })

    Sheet(known.name, onDone) {
        known.parameters.forEachIndexed { index, parameter ->
            Field(
                parameter.name,
                typed[parameter.name].orEmpty(),
                { typed[parameter.name] = it },
                example = parameter.usual,
                problem = run?.problems?.getOrNull(index),
                style = Figures,
            )
        }
        PressButton(
            stringResource(R.string.run),
            {
                run?.action?.let { action ->
                    line.presses.press(action)
                    onDone()
                }
            },
            look = Look.PRIMARY,
            refused = known.run.refused ?: run?.problems?.firstNotNullOfOrNull { it },
        )
    }
}
