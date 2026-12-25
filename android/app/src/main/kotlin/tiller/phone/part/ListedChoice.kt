package tiller.phone.part

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.theme.LocalPaint

@Composable
fun ListedChoice(label: String, names: List<String>, chosen: Int, onChoose: (Int) -> Unit) {
    val paint = LocalPaint.current

    Column(Modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = label }) {
        Text(label, color = paint.muted, style = MaterialTheme.typography.bodySmall)
        names.forEachIndexed { index, name ->
            val isChosen = index == chosen

            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp).selectable(isChosen, role = Role.RadioButton) {
                    onChoose(index)
                },
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Text(name, Modifier.weight(1f), color = if (isChosen) paint.accent else paint.text)

                if (isChosen) {
                    Glyph(R.drawable.icon_check, tint = paint.accent)
                }
            }
        }
    }
}
