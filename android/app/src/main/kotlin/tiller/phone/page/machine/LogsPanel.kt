package tiller.phone.page.machine

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.core.content.FileProvider
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.log.LogResult
import tiller.phone.part.ActionButton
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownLog
import uniffi.tiller_mobile.ShownLogs

@Composable
fun LogsPanel(logs: ShownLogs, line: Line) {
    val context = LocalContext.current
    val result = line.logs.result

    LaunchedEffect(result) {
        if (result is LogResult.Ready) {
            share(context, result.file)
            line.logs.shared()
        }
    }

    Panel(stringResource(R.string.logs)) {
        logs.free?.let { Quiet(it) }
        logs.blank?.let { Quiet(it) }
        when (result) {
            LogResult.Fetching -> Quiet(stringResource(R.string.opening_log))
            LogResult.Failed -> Quiet(stringResource(R.string.log_not_fetched))
            is LogResult.Ready, null -> Unit
        }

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
    val download = stringResource(R.string.download_log, log.name)

    OpenRow({ line.logs.open(log.fetch) }) {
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

private fun share(context: Context, file: java.io.File) {
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
    val intent = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_STREAM, uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }

    try {
        context.startActivity(Intent.createChooser(intent, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(context, R.string.log_not_opened, Toast.LENGTH_LONG).show()
    }
}
