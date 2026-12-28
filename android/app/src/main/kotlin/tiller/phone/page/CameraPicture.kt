package tiller.phone.page

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import kotlin.math.roundToInt
import tiller.phone.R
import tiller.phone.part.Empty
import tiller.phone.part.PressButton
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownCameraCard
import uniffi.tiller_mobile.ShownCameraFeed

private const val USUAL_SHAPE = 4f / 3f
private const val HALF_A_TURN = 180

@Composable
fun CameraPicture(camera: ShownCameraCard, watching: Watching) {
    val moving = watching.moving
    val still = watching.still
    val shape = shapeOf(camera)

    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val sizing =
            if (moving != null || still != null) {
                Modifier.fillMaxWidth().aspectRatio(shape)
            } else {
                Modifier.fillMaxWidth().heightIn(min = maxWidth / shape)
            }

        Box(
            sizing
                .clip(MaterialTheme.shapes.small)
                .background(LocalPaint.current.ground)
                .onGloballyPositioned {
                    watching.isInSight = !it.boundsInWindow().isEmpty
                    watching.side = maxOf(it.size.width, it.size.height)
                },
            Alignment.Center,
        ) {
            when {
                moving != null -> MovingPicture(moving, camera)
                still != null -> StillPicture(still, camera)
                else -> NoPicture(camera, watching)
            }
        }
    }
}

@Composable
private fun BoxScope.MovingPicture(frame: Frame, camera: ShownCameraCard) {
    Canvas(Modifier.matchParentSize(), camera.spoken) { drawTurned(frame.bitmap, camera) }
}

@Composable
private fun BoxScope.StillPicture(picture: Bitmap, camera: ShownCameraCard) {
    Image(picture.asImageBitmap(), camera.spoken, Modifier.matchParentSize())
}

private fun DrawScope.drawTurned(picture: Bitmap, camera: ShownCameraCard) {
    val degrees = camera.rotationDegrees.toInt()
    val room = if (degrees % HALF_A_TURN == 0) size else Size(size.height, size.width)
    val scale = minOf(room.width / picture.width, room.height / picture.height)
    val drawn = IntSize((picture.width * scale).roundToInt(), (picture.height * scale).roundToInt())
    val corner = IntOffset((center.x - drawn.width / 2f).roundToInt(), (center.y - drawn.height / 2f).roundToInt())

    withTransform({
        scale(if (camera.isMirroredAcross) -1f else 1f, if (camera.isMirroredDown) -1f else 1f, center)
        rotate(degrees.toFloat(), center)
    }) {
        drawImage(picture.asImageBitmap(), dstOffset = corner, dstSize = drawn, filterQuality = FilterQuality.Low)
    }
}

@Composable
private fun NoPicture(camera: ShownCameraCard, watching: Watching) {
    val unseen = camera.feed as? ShownCameraFeed.Unseen
    val browser = LocalUriHandler.current
    val words = unseen?.words ?: watching.trouble(camera) ?: watching.state?.words.orEmpty()

    Empty(
        R.drawable.icon_cameras,
        if (camera.isOn) stringResource(R.string.no_picture_yet) else camera.state,
        words,
    ) {
        unseen?.link?.let { link ->
            PressButton(stringResource(R.string.open_in_the_browser), { browser.openUri(link) })
        }
    }
}

private fun shapeOf(camera: ShownCameraCard): Float {
    val shape = if (camera.height > 0u) camera.width.toFloat() / camera.height.toFloat() else USUAL_SHAPE
    val isUpright = camera.rotationDegrees.toInt() % HALF_A_TURN != 0

    return if (isUpright && shape > 0) 1 / shape else shape.takeIf { it > 0 } ?: USUAL_SHAPE
}
