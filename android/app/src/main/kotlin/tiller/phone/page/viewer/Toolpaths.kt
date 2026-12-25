package tiller.phone.page.viewer

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.core.graphics.createBitmap
import java.nio.ByteBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.withContext
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import tiller.phone.viewer.Fingers
import tiller.phone.viewer.PictureSize
import tiller.phone.viewer.pictureSizeFor
import uniffi.tiller_mobile.PrinterPictureArea
import uniffi.tiller_mobile.ShownViewerPicture

@Composable
fun Toolpaths(line: Line, spoken: String, modifier: Modifier) {
    val paint = LocalPaint.current
    val density = LocalDensity.current.density
    var shown by remember { mutableStateOf(IntSize.Zero) }
    var picture by remember(line) { mutableStateOf<ImageBitmap?>(null) }
    val size = pictureSizeFor(shown.width, shown.height, density)

    LaunchedEffect(line, size, density, paint.viewerColours, line.connections) {
        if (size != null) {
            val area = PrinterPictureArea(size.width.toUInt(), size.height.toUInt(), size.density)
            val colours = paint.viewerColours

            line.ask { line.printer.showPicture(area, colours) }
        }
    }
    LaunchedEffect(line) {
        snapshotFlow { line.showing.picturesPainted }
            .conflate()
            .collect { picture = withContext(Dispatchers.Default) { line.printer.picture()?.let(::imageOf) } }
    }

    Box(
        modifier
            .clip(MaterialTheme.shapes.medium)
            .background(paint.panel)
            .border(1.dp, paint.border, MaterialTheme.shapes.medium)
            .onSizeChanged { shown = it }
            .semantics { contentDescription = spoken }
            .fingers(line, size),
    ) {
        picture?.let { Image(it, contentDescription = null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit) }
    }
}

private fun Modifier.fingers(line: Line, asked: PictureSize?): Modifier =
    pointerInput(line, asked) {
        val into = asked ?: return@pointerInput
        val hands =
            Fingers(
                { finger, x, y -> line.printer.viewerTake(finger, x, y) },
                { finger, x, y -> line.printer.viewerMove(finger, x, y) },
                { finger -> line.printer.viewerLetGo(finger) },
            )

        try {
            awaitPointerEventScope {
                while (true) {
                    awaitPointerEvent().changes.forEach { change ->
                        hands.touched(
                            change.id.value.toInt(),
                            change.previousPressed,
                            change.pressed,
                            into.atX(change.position.x, this@pointerInput.size.width),
                            into.atY(change.position.y, this@pointerInput.size.height),
                        )
                        change.consume()
                    }
                }
            }
        } finally {
            hands.letAllGo()
        }
    }

private fun imageOf(picture: ShownViewerPicture): ImageBitmap {
    val bitmap = createBitmap(picture.width.toInt(), picture.height.toInt())

    bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(picture.pixels))

    return bitmap.asImageBitmap()
}
