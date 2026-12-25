package tiller.phone.part

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownTone

@Composable
fun StateWords(words: String, tone: ShownTone, modifier: Modifier = Modifier) {
    val paint = LocalPaint.current

    Row(
        modifier.semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(6.dp),
        Alignment.CenterVertically,
    ) {
        Box(Modifier.size(8.dp).background(paint.of(tone), CircleShape))
        Text(words, color = paint.muted, style = MaterialTheme.typography.bodyMedium)
    }
}
