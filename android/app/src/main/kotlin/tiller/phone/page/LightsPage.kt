package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line

@Composable
fun LightsPage(line: Line) {
    val lights = line.showing.lights

    LaunchedEffect(line) { line.readTheLights() }

    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        lights.blank?.let { blank -> Panel(blank.title, false) { Quiet(blank.words) } }
        lights.strips.forEach { strip ->
            Panel(strip.name, false) {
                Quiet(strip.about)
                strip.picture?.let { Quiet(it.words) }
                Text(strip.says)
                strip.troubles.forEach { Quiet(it) }
                PressButton(strip.switch.label, { line.presses.press(strip.switch.action) }, refused = strip.switch.refused)
                strip.follow?.let { follow -> PressButton(follow.label, { line.presses.press(follow.action) }, refused = follow.refused) }
            }
        }
    }
}
