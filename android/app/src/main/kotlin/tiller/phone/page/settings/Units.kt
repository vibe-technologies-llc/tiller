package tiller.phone.page.settings

import androidx.compose.runtime.Composable
import tiller.phone.part.Choice
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.Words

@Composable
fun UnitsSection(line: Line) {
    val settings = line.showing.settings

    settings.refused?.let { Quiet(it) }
    settings.units.forEach { unit ->
        Choice(
            unit.label,
            unit.choices.map { it.label },
            unit.choices.indexOfFirst { it.isOn },
            { line.presses.press(unit.choices[it].choose.action) },
            style = Words.bodyMedium,
        )
    }
}
