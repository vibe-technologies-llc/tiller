package tiller.phone.page.timelapse

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Facts
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.picture.Pictures
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownAddress
import uniffi.tiller_mobile.ShownRendering
import uniffi.tiller_mobile.ShownTimelapseHead
import uniffi.tiller_mobile.ShownTimelapseSetting

private val TALLEST_PICTURE = 260.dp

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HeadPanel(head: ShownTimelapseHead, switch: ShownTimelapseSetting?, line: Line) {
    Panel(stringResource(R.string.timelapse)) {
        switch?.let { SettingRow(it, line.presses) }
        StateWords(head.headline, head.tone)
        Text(head.words)
        head.trouble?.let { Quiet(it) }
        head.rendering?.let { Rendering(it) }
        LastPicture(head.picture, head.caption, line.pictures)
        Facts(head.facts)

        if (head.buttons.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                head.buttons.forEach { ActionButton(it, line.presses) }
            }
        }

        head.buttons.mapNotNull { it.refused }.distinct().forEach { Quiet(it) }
    }
}

@Composable
private fun Rendering(rendering: ShownRendering) {
    val paint = LocalPaint.current
    val making = stringResource(R.string.making_the_video)
    val described =
        Modifier.fillMaxWidth().semantics {
            contentDescription = making
            stateDescription = rendering.words
        }

    Quiet(rendering.words)

    when (val fraction = rendering.fraction) {
        null -> LinearProgressIndicator(described, color = paint.accent, trackColor = paint.border)

        else ->
            LinearProgressIndicator(
                progress = { fraction.toFloat().coerceIn(0f, 1f) },
                described,
                color = paint.accent,
                trackColor = paint.border,
            )
    }
}

@Composable
private fun LastPicture(path: String?, caption: String, pictures: Pictures) {
    var picture by remember(pictures) { mutableStateOf<Bitmap?>(null) }

    LaunchedEffect(path, caption, pictures) {
        if (path == null) {
            picture = null
        } else {
            pictures.fetch(ShownAddress(path, isAtThePrinter = true))?.let { picture = it }
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        picture?.let {
            Image(
                it.asImageBitmap(),
                contentDescription = caption,
                Modifier.fillMaxWidth().heightIn(max = TALLEST_PICTURE).clip(MaterialTheme.shapes.small),
                contentScale = ContentScale.Fit,
            )
        }
        Quiet(caption)
    }
}
