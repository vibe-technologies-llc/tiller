package tiller.phone.shell

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Presses

@Composable
fun Question(presses: Presses) {
    val question = presses.asked?.question ?: return

    Asking(question.title, question.consequence, question.yes, question.no, presses::agree, presses::decline)
}

@Composable
fun Asking(
    title: String,
    consequence: String,
    yes: String,
    no: String,
    onYes: () -> Unit,
    onNo: () -> Unit,
) {
    Sheet(title, onNo) {
        if (consequence.isNotEmpty()) {
            Quiet(consequence)
        }

        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            PressButton(no, onNo, Modifier.weight(1f))
            PressButton(yes, onYes, Modifier.weight(1f), Look.PRIMARY)
        }
    }
}
