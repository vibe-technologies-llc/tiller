package tiller.phone.part

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import tiller.phone.theme.LocalPaint

@Composable
fun Empty(
    @DrawableRes icon: Int,
    title: String,
    words: String,
    modifier: Modifier = Modifier,
    button: @Composable () -> Unit = {},
) {
    val paint = LocalPaint.current

    Column(
        modifier.fillMaxWidth().padding(24.dp),
        Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        Glyph(icon, size = 28.dp, tint = paint.muted)
        Text(title, style = MaterialTheme.typography.titleSmall, textAlign = TextAlign.Center)
        Text(words, color = paint.muted, textAlign = TextAlign.Center)
        button()
    }
}
