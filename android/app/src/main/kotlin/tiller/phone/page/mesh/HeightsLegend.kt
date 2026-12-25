package tiller.phone.page.mesh

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HeightsLegend(scale: List<String>) {
    val paint = LocalPaint.current

    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(Modifier.fillMaxWidth().height(10.dp).clearAndSetSemantics {}) {
            paint.heights.forEach { shade -> Box(Modifier.weight(1f).fillMaxHeight().background(shade)) }
        }
        FlowRow(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            itemVerticalAlignment = Alignment.Top,
        ) {
            scale.forEach { words ->
                Text(words, Modifier.padding(end = 8.dp), color = paint.muted, style = MaterialTheme.typography.bodySmall.merge(Figures))
            }
        }
    }
}
