package tiller.phone.page.file

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.GlyphButton
import tiller.phone.part.PictureOfPrint
import tiller.phone.part.Quiet
import tiller.phone.picture.Pictures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownFile

@Composable
fun FileRow(file: ShownFile, pictures: Pictures, onOpen: () -> Unit, onMore: () -> Unit) {
    val paint = LocalPaint.current

    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f)
                .clickable(onClick = onOpen)
                .semantics { contentDescription = file.spoken }
                .heightIn(min = 64.dp)
                .padding(start = 16.dp, top = 8.dp, bottom = 8.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            PictureOfPrint(file.picture, pictures, 48.dp, file.isFolder)
            Column(Modifier.fillMaxWidth().clearAndSetSemantics {}) {
                Text(
                    file.name,
                    color = if (file.isBeingPrinted) paint.accent else paint.text,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Quiet(file.facts)
            }
        }

        GlyphButton(R.drawable.icon_deeds, stringResource(R.string.more_about, file.name), onMore)
    }
}
