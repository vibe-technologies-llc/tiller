package tiller.phone.page.card

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Empty
import tiller.phone.part.Facts
import tiller.phone.part.LabeledRow
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PictureOfPrint
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.shell.LocalGoTo
import tiller.phone.shell.PageHere
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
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

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Print(job: ShownJob, line: Line) {
    val goTo = LocalGoTo.current

    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        PictureOfPrint(job.picture, line.pictures, 96.dp)
        Column(Modifier.widthIn(min = 160.dp).weight(1f), Arrangement.spacedBy(4.dp)) {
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

    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
        val look = if (job.next.action == PrinterAction.Pause) Look.PLAIN else Look.PRIMARY

        ActionButton(job.next, line.presses, Modifier.widthIn(min = 128.dp).weight(1f), look = look)
        job.cancel?.let { ActionButton(it, line.presses, Modifier.widthIn(min = 128.dp).weight(1f), look = Look.DANGER) }
    }

    job.parts?.let { PrintParts(it, line.presses) }

    job.viewing?.let { path ->
        PressButton(
            job.viewLabel,
            {
                line.viewToolpaths(path)
                goTo(PageHere.VIEWER)
            },
            look = Look.BARE,
        )
    }
}

@Composable
private fun Progress(job: ShownJob) {
    val paint = LocalPaint.current

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        LabeledRow(
            leading = {
                Text(
                    job.share,
                    fontWeight = FontWeight.Bold,
                    style = MaterialTheme.typography.titleLarge.merge(Figures),
                    softWrap = false,
                )
            },
            trailing = { job.left?.let { Quiet(stringResource(R.string.left, it), softWrap = false) } },
            itemVerticalAlignment = Alignment.Bottom,
        )
        LinearProgressIndicator(
            progress = { job.fraction.toFloat() },
            modifier = Modifier.fillMaxWidth().clearAndSetSemantics {},
            color = paint.of(job.tone),
            trackColor = paint.border,
            drawStopIndicator = {},
        )
    }
}
