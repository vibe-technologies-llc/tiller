package tiller.phone.page.file

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.file.Transfers
import tiller.phone.part.GlyphButton
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Presses
import tiller.phone.theme.LocalPaint

private val MOST_HEIGHT = 220.dp

@Composable
fun TransferList(transfers: Transfers, presses: Presses) {
    val shown = transfers.shown
    val paint = LocalPaint.current

    if (shown.rows.isEmpty()) {
        return
    }

    Column(Modifier.fillMaxWidth().heightIn(max = MOST_HEIGHT).verticalScroll(rememberScrollState())) {
        Row(Modifier.padding(start = 16.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Quiet(shown.words, Modifier.weight(1f))

            if (!shown.isBusy) {
                PressButton(stringResource(R.string.clear), transfers::putAway, look = Look.BARE)
            }
        }

        shown.rows.forEach { row ->
            Row(Modifier.padding(start = 16.dp, end = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
                    if (row.name.isNotEmpty()) {
                        Text(row.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Text(row.words, color = paint.of(row.tone))

                    row.fraction?.let { fraction ->
                        LinearProgressIndicator({ fraction.toFloat() }, Modifier.fillMaxWidth(), paint.accent)
                    }
                }

                row.print?.let { print ->
                    PressButton(print.label, { presses.press(print.action) }, refused = print.refused)
                }

                if (row.canBeCalledOff) {
                    GlyphButton(
                        R.drawable.icon_close,
                        stringResource(R.string.stop_moving, row.name),
                        { transfers.callOff(row.id) },
                    )
                }
            }
        }
        HorizontalDivider(Modifier.padding(top = 4.dp), color = paint.border)
    }
}
