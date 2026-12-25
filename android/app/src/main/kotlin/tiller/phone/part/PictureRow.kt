package tiller.phone.part

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.picture.Pictures

@Composable
fun PictureRow(
    picture: String?,
    pictures: Pictures,
    spoken: String,
    onOpen: () -> Unit,
    words: @Composable ColumnScope.() -> Unit,
) {
    Row(
        Modifier.fillMaxWidth()
            .clickable(onClick = onOpen)
            .semantics { contentDescription = spoken }
            .heightIn(min = 64.dp)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        PictureOfPrint(picture, pictures, 48.dp)
        Column(Modifier.weight(1f).clearAndSetSemantics {}, content = words)
    }
}
