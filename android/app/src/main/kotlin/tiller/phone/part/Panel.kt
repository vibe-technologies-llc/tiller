package tiller.phone.part

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.theme.LocalPaint

@Composable
fun Panel(title: String, isOld: Boolean = false, content: @Composable ColumnScope.() -> Unit) {
    val paint = LocalPaint.current

    Surface(
        Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.medium,
        color = paint.panel,
        contentColor = paint.text,
        border = BorderStroke(1.dp, paint.border),
    ) {
        Column {
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall)

                if (isOld) {
                    Quiet(stringResource(R.string.not_up_to_date))
                }
            }
            HorizontalDivider(color = paint.border)
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp), content = content)
        }
    }
}

@Composable
fun Quiet(words: String, modifier: Modifier = Modifier) {
    Text(words, modifier, color = LocalPaint.current.muted, style = MaterialTheme.typography.bodyMedium)
}
