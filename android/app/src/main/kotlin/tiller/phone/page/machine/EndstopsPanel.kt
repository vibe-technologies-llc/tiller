package tiller.phone.page.machine

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import uniffi.tiller_mobile.ShownButton
import uniffi.tiller_mobile.ShownEndstops
import uniffi.tiller_mobile.ShownTone

@Composable
fun EndstopsPanel(endstops: ShownEndstops?, ask: ShownButton, line: Line) {
    Panel(stringResource(R.string.endstops)) {
        endstops?.let { asked ->
            Quiet(asked.asked)

            if (asked.rows.isEmpty()) {
                Quiet(stringResource(R.string.no_endstop))
            }

            asked.rows.forEach { row ->
                Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, Arrangement.spacedBy(12.dp)) {
                    Text(row.name, Modifier.weight(1f))
                    StateWords(row.state, if (row.isTriggered) ShownTone.WARNING else ShownTone.GOOD)
                }
            }
        }
        ActionButton(ask, line.presses)
    }
}
