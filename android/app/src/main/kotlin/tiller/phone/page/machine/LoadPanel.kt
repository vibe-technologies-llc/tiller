package tiller.phone.page.machine

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.theme.Figures
import uniffi.tiller_mobile.ShownLoad

@Composable
fun LoadPanel(load: List<ShownLoad>) {
    Panel(stringResource(R.string.load)) {
        load.forEach { row ->
            Column(Modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = row.spoken }) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                    Text(row.name, Modifier.weight(1f))
                    Text(row.now, style = Figures)
                }
                Quiet(row.beside)
            }
        }
    }
}
