package tiller.phone.shell

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.part.ActionButton
import tiller.phone.part.Glyph
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.iconOfTrouble
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownBanner

@Composable
fun Banner(line: Line, onSignIn: () -> Unit, modifier: Modifier = Modifier) {
    val banner = line.showing.standing.banner ?: return
    val paint = LocalPaint.current

    Column(
        modifier
            .fillMaxWidth()
            .background(paint.raised)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(6.dp),
    ) {
        Row(
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            Glyph(iconOfTrouble(banner.icon), tint = paint.of(banner.tone))
            Text(banner.headline, style = MaterialTheme.typography.titleSmall)
        }
        banner.klippersWords?.let { Text(it) }
        banner.explanation?.let { Quiet(it) }
        banner.age?.let { Quiet(it) }
        Remedies(line, banner, onSignIn)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Remedies(line: Line, banner: ShownBanner, onSignIn: () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        banner.signInAtCloudflare?.let { PressButton(it, onSignIn, look = Look.PRIMARY) }
        banner.remedies.forEach { ActionButton(it, line.presses) }
        banner.tryNow?.let { PressButton(it.label, line::lookNow, refused = it.refused) }
        banner.samePrinter?.let { PressButton(it.label, { line.ask(line.printer::itIsTheSamePrinter) }) }
    }
}
