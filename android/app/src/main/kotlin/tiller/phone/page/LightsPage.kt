package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.core.graphics.toColorInt
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.PressButton
import tiller.phone.printer.Line

@Composable
fun LightsPage(line: Line) {
    val lights = line.showing.lights

    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        lights.blank?.let { blank -> Panel(blank.title, false) { Quiet(blank.words) } }
        lights.strips.forEach { strip ->
            Panel(strip.name, false) {
                Quiet(strip.about)
                Row(Modifier.fillMaxWidth()) {
                    strip.cells.forEach { cell -> androidx.compose.foundation.Canvas(Modifier.weight(1f)) { drawRect(Color(cell.toColorInt())) } }
                }
                Text(strip.says)
                strip.troubles.forEach { Quiet(it) }
                PressButton(strip.turn.label, { line.presses.press(strip.turn.action) }, refused = strip.turn.refused)
                strip.follow?.let { follow -> PressButton(follow.label, { line.presses.press(follow.action) }, refused = follow.refused) }
            }
        }
    }
}
