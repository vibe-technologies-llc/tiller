package tiller.phone.page.card

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Empty
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PictureOfPrint
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownFact
import uniffi.tiller_mobile.ShownJob

@Composable
fun PrintCard(title: String, line: Line) {
    val shown = line.showing.job
    val job = shown.job

    Panel(title, isOld = job?.isOld == true) {
        when (job) {
            null -> Empty(R.drawable.icon_printer, shown.blank.title, shown.blank.words)
            else -> Print(job, line)
        }
    }
}

@Composable
private fun Print(job: ShownJob, line: Line) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        PictureOfPrint(job.picture, line.pictures, 96.dp)
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
            Text(
                job.name,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.titleSmall,
            )
            StateWords(job.headline, job.tone)

            if (job.message.isNotEmpty()) {
                Quiet(job.message)
            }
        }
    }

    if (job.isUnderWay) {
        Progress(job)
    }

    Facts(job.facts)

    job.afterwards?.let { afterwards ->
        Quiet(afterwards.words)
        ActionButton(afterwards.callOff, line.presses)
    }

    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        val look = if (job.next.action == PrinterAction.Pause) Look.PLAIN else Look.PRIMARY

        ActionButton(job.next, line.presses, Modifier.weight(1f), look = look)
        job.cancel?.let { ActionButton(it, line.presses, Modifier.weight(1f), look = Look.DANGER) }
    }
}

@Composable
private fun Progress(job: ShownJob) {
    val paint = LocalPaint.current

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.Bottom) {
            Text(
                job.share,
                Modifier.weight(1f),
                fontWeight = FontWeight.Bold,
                style = MaterialTheme.typography.titleLarge.merge(Figures),
            )
            job.left?.let { Quiet(stringResource(R.string.left, it)) }
        }
        LinearProgressIndicator(
            progress = { job.fraction.toFloat() },
            modifier = Modifier.fillMaxWidth().clearAndSetSemantics {},
            color = paint.of(job.tone),
            trackColor = paint.border,
            drawStopIndicator = {},
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Facts(facts: List<ShownFact>) {
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        maxItemsInEachRow = 2,
    ) {
        facts.forEach { fact ->
            Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}) {
                Text(fact.label, color = LocalPaint.current.muted, style = MaterialTheme.typography.bodySmall)
                Text(fact.value, style = Figures)
            }
        }
    }
}
