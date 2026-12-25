package tiller.phone.page.machine

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownAddress
import uniffi.tiller_mobile.ShownLog
import uniffi.tiller_mobile.ShownLogs

@Composable
fun LogsPanel(logs: ShownLogs, line: Line) {
    Panel(stringResource(R.string.logs)) {
        logs.free?.let { Quiet(it) }
        logs.blank?.let { Quiet(it) }
        logs.rows.forEachIndexed { index, log ->
            if (index > 0) {
                HorizontalDivider(color = LocalPaint.current.border)
            }

            Log(log, line)
        }
        logs.older?.let { Quiet(it) }
        ActionButton(logs.rollOver, line.presses)
    }
}

@Composable
private fun Log(log: ShownLog, line: Line) {
    val browser = LocalUriHandler.current
    val download = stringResource(R.string.download_log, log.name)

    OpenRow({ browser.openUri(line.printer.urlOf(ShownAddress(log.fetch, isAtThePrinter = true))) }) {
        Row(
            Modifier.semantics(mergeDescendants = true) { contentDescription = download },
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(log.name)
                Quiet(log.changed)
            }
            Quiet(log.size)
        }
    }
}
