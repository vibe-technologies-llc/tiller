package tiller.phone.shell

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.part.PressButton
import tiller.phone.printer.Line

@Composable
fun ReplacingQuestion(line: Line) {
    val question = line.transfers.question ?: return

    Asking(
        question.title,
        question.consequence,
        question.yes,
        question.no,
        { line.transfers.answer(true) },
        { line.transfers.answer(false) },
    )
}

@Composable
fun StoppingQuestion(desk: Desk) {
    val asked = desk.stopping ?: return
    val question = asked.question

    Asking(
        question.title,
        question.consequence,
        question.yes,
        question.no,
        { desk.answerStopping(true) },
        { desk.answerStopping(false) },
    )
}

@Composable
fun IntoWhichPrinter(desk: Desk) {
    val arrived = desk.arrived ?: return

    if (desk.stopping != null) {
        return
    }

    val printers = desk.kept.printers

    if (printers.size == 1) {
        LaunchedEffect(arrived) { desk.sendWhatArrivedTo(printers.single()) }
        return
    }

    if (printers.isEmpty()) {
        return
    }

    Sheet(stringResource(R.string.upload_to_which), desk::turnAway) {
        printers.forEach { printer ->
            PressButton(printer.name, { desk.sendWhatArrivedTo(printer) }, Modifier.fillMaxWidth())
        }
    }
}
