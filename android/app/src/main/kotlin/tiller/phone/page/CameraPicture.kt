package tiller.phone.page

import android.graphics.Bitmap
import android.graphics.Matrix
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import tiller.phone.R
import tiller.phone.part.Empty
import tiller.phone.part.PressButton
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownCameraCard
import uniffi.tiller_mobile.ShownCameraFeed

private const val USUAL_SHAPE = 4f / 3f
private const val HALF_A_TURN = 180

@Composable
fun CameraPicture(camera: ShownCameraCard, line: Line) {
    var picture by remember(camera.id) { mutableStateOf<Bitmap?>(null) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val still = camera.still.takeIf { camera.isOn }

    LaunchedEffect(line, still, camera.rotationDegrees, camera.isMirroredAcross, camera.isMirroredDown) {
        if (still == null) {
            picture = null
            return@LaunchedEffect
        }

        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                picture = line.pictures.fetch(still.address)?.let { turned(it, camera) }
                delay(still.everyMilliseconds.toLong())
            }
        }
    }

    Box(
        Modifier.fillMaxWidth()
            .aspectRatio(shapeOf(camera))
            .clip(MaterialTheme.shapes.small)
            .background(LocalPaint.current.ground),
        Alignment.Center,
    ) {
        when (val shown = picture) {
            null -> NoPicture(camera)
            else -> Image(shown.asImageBitmap(), camera.spoken, Modifier.matchParentSize())
        }
    }
}

@Composable
private fun NoPicture(camera: ShownCameraCard) {
    val unseen = camera.feed as? ShownCameraFeed.Unseen
    val browser = LocalUriHandler.current

    Empty(
        R.drawable.icon_cameras,
        if (camera.isOn) stringResource(R.string.no_picture_yet) else camera.state,
        unseen?.words ?: camera.trouble.orEmpty(),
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

private fun turned(picture: Bitmap, camera: ShownCameraCard): Bitmap {
    val turn = Matrix()

    turn.postRotate(camera.rotationDegrees.toFloat())
    turn.postScale(if (camera.isMirroredAcross) -1f else 1f, if (camera.isMirroredDown) -1f else 1f)

    return if (turn.isIdentity) {
        picture
    } else {
        Bitmap.createBitmap(picture, 0, 0, picture.width, picture.height, turn, true)
    }
}
