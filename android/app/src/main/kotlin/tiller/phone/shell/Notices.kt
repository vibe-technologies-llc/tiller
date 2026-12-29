package tiller.phone.shell

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.GlyphButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint

fun areNoticesAbove(isTyping: Boolean, isAtThePrinters: Boolean, page: PageHere) =
    isTyping || (!isAtThePrinters && page == PageHere.CONSOLE)

@Composable
fun Notices(line: Line, modifier: Modifier = Modifier, isCramped: Boolean = false) {
    val trouble = line.presses.trouble
    val passTrouble = line.troubleOfPass
    val notices = line.showing.notices

    if (trouble == null && passTrouble == null && notices.isEmpty()) {
        return
    }

    Column(
        modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = if (isCramped) 2.dp else 8.dp),
        Arrangement.spacedBy(if (isCramped) 4.dp else 8.dp),
        Alignment.CenterHorizontally,
    ) {
        trouble?.let { Notice(it, null, isCramped, line.presses::forgetTheTrouble) }
        passTrouble?.let { Notice(it, null, isCramped) { line.troubleOfPass = null } }
        notices.forEach { notice ->
            key(notice.id) {
                Notice(notice.title, notice.words, isCramped) { line.ask { line.printer.dismiss(notice.id) } }
            }
        }
    }
}

@Composable
fun Notice(title: String, words: String?, isCramped: Boolean = false, onDismiss: () -> Unit) {
    val paint = LocalPaint.current

    Surface(
        Modifier.widthIn(max = 560.dp).fillMaxWidth().semantics { liveRegion = LiveRegionMode.Assertive },
        shape = MaterialTheme.shapes.medium,
        color = paint.raised,
        contentColor = paint.text,
        border = BorderStroke(1.dp, paint.border),
    ) {
        Row(Modifier.padding(start = 16.dp), verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f).padding(vertical = if (isCramped) 4.dp else 10.dp)) {
                Text(title, style = MaterialTheme.typography.titleSmall)
                words?.takeIf(String::isNotEmpty)?.let { Quiet(it) }
            }
            GlyphButton(R.drawable.icon_close, stringResource(R.string.dismiss), onDismiss)
        }
    }
}
