package tiller.phone.shell

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import tiller.phone.Desk
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.cloudflareSignInWords

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Aside(desk: Desk, line: Line) {
    val standing = line.showing.standing
    val warning = standing.passWarning
    val declined = desk.kept.printers.firstOrNull { it.id == line.saved.id }?.declinedAway
    val offered = standing.offeredAway?.takeIf { it.address != declined }

    if (warning == null && offered == null) {
        return
    }

    val words = remember { cloudflareSignInWords() }

    Column(
        Modifier.fillMaxWidth().background(LocalPaint.current.raised).padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(6.dp),
    ) {
        if (warning != null) {
            Quiet(warning)
            PressButton(words.again, desk::signInAtCloudflare)
        } else if (offered != null) {
            Quiet(offered.words)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                PressButton(offered.takeIt, { desk.takeTheOtherWay(line.saved, offered.address) }, look = Look.PRIMARY)
                PressButton(offered.declineIt, { desk.declineTheOtherWay(line.saved, offered.address) })
            }
        }
    }
}
