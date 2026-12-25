package tiller.phone.shell

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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

@Composable
fun Notices(line: Line, modifier: Modifier = Modifier) {
    Column(modifier.padding(12.dp), Arrangement.spacedBy(8.dp)) {
        line.presses.trouble?.let { Notice(it, null, line.presses::forgetTheTrouble) }
        line.showing.notices.forEach { notice ->
            Notice(notice.title, notice.words) { line.ask { line.printer.dismiss(notice.id) } }
        }
    }
}

@Composable
fun Notice(title: String, words: String?, onDismiss: () -> Unit) {
    val paint = LocalPaint.current

    Surface(
        Modifier.widthIn(max = 560.dp).fillMaxWidth().semantics { liveRegion = LiveRegionMode.Assertive },
        shape = MaterialTheme.shapes.medium,
        color = paint.raised,
        contentColor = paint.text,
        border = BorderStroke(1.dp, paint.border),
    ) {
        Row(Modifier.padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(vertical = 10.dp)) {
                Text(title, style = MaterialTheme.typography.titleSmall)
                words?.takeIf(String::isNotEmpty)?.let { Quiet(it) }
            }
            GlyphButton(R.drawable.icon_close, stringResource(R.string.dismiss), onDismiss)
        }
    }
}
