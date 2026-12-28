package tiller.phone.part

import androidx.compose.foundation.border
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint

private const val ROOM_AROUND = 3f

@Composable
fun Choice(
    label: String,
    names: List<String>,
    chosen: Int,
    onChoose: (Int) -> Unit,
    modifier: Modifier = Modifier,
    style: TextStyle = Figures,
    isNamed: Boolean = true,
    keepsWhole: Boolean = false,
) {
    val paint = LocalPaint.current
    val shape = MaterialTheme.shapes.small
    val chosenGround = Modifier.background(paint.raised, shape).border(1.dp, paint.accent, shape)

    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {

        if (isNamed) {
            Text(label, color = paint.muted, style = MaterialTheme.typography.bodySmall)
        }
        FlowRow(
            Modifier.fillMaxWidth()
                .clip(shape)
                .background(paint.ground)
                .border(1.dp, paint.border, shape)
                .selectableGroup()
                .semantics { contentDescription = label },
        ) {
            names.forEachIndexed { index, name ->
                val isChosen = index == chosen

                Box(
                    Modifier.weight(if (keepsWhole) name.length + ROOM_AROUND else 1f)
                        .heightIn(min = 48.dp)
                        .selectable(isChosen, role = Role.RadioButton) { onChoose(index) }
                        .padding(3.dp)
                        .then(if (isChosen) chosenGround else Modifier)
                        .padding(horizontal = 2.dp, vertical = 6.dp),
                    Alignment.Center,
                ) {
                    Text(
                        name,
                        color = if (isChosen) paint.accent else paint.muted,
                        style = style,
                        textAlign = TextAlign.Center,
                        softWrap = !keepsWhole,
                    )
                }
            }
        }
    }
}
