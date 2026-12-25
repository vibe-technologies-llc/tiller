package tiller.phone.part

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.Dp
import tiller.phone.R
import tiller.phone.picture.Pictures
import tiller.phone.theme.LocalPaint

@Composable
fun PictureOfPrint(path: String?, pictures: Pictures, side: Dp, isFolder: Boolean = false) {
    val paint = LocalPaint.current
    var picture by remember(path, pictures) { mutableStateOf(path?.let(pictures::alreadyHere)) }

    LaunchedEffect(path, pictures) {
        if (path != null && picture == null) {
            picture = pictures.atThePrinter(path)
        }
    }

    Box(
        Modifier.size(side).clip(MaterialTheme.shapes.small).background(paint.ground),
        Alignment.Center,
    ) {
        when (val shown = picture) {
            null -> Glyph(if (isFolder) R.drawable.icon_files else R.drawable.icon_file, tint = paint.muted)
            else -> Image(shown.asImageBitmap(), contentDescription = null, Modifier.matchParentSize())
        }
    }
}
