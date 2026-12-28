package tiller.phone.part

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownFact

private const val LARGE_FONT_SCALE = 1.3f
private val NARROWEST_FACT_WHEN_LARGE = 140.dp

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Facts(facts: List<ShownFact>) {
    val minWidth = if (LocalDensity.current.fontScale > LARGE_FONT_SCALE) NARROWEST_FACT_WHEN_LARGE else 0.dp

    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        maxItemsInEachRow = 2,
    ) {
        facts.forEach { fact ->
            Column(Modifier.widthIn(min = minWidth).weight(1f).semantics(mergeDescendants = true) {}) {
                Text(fact.label, color = LocalPaint.current.muted, style = MaterialTheme.typography.bodySmall)
                Text(fact.value, style = Figures)
            }
        }
    }
}
