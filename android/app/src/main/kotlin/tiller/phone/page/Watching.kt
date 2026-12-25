package tiller.phone.page

import android.graphics.Bitmap
import android.graphics.Matrix
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tiller.phone.picture.Frames
import tiller.phone.printer.Line
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.PrinterCameraListener
import uniffi.tiller_mobile.ShownCameraCard
import uniffi.tiller_mobile.ShownCameraWatch

private const val FRAMES_UNTIL_THE_PICTURE_BEFORE_IS_DRAWN_NO_MORE = 2

class Frame(val bitmap: Bitmap)

class Watching {
    var moving by mutableStateOf<Frame?>(null)
    var still by mutableStateOf<Bitmap?>(null)
    var state by mutableStateOf<ShownCameraWatch?>(null)
    var isInSight by mutableStateOf(false)
    var side by mutableIntStateOf(0)

    fun trouble(camera: ShownCameraCard): String? = state?.trouble ?: camera.trouble
}

@Composable
fun rememberWatching(camera: ShownCameraCard, line: Line): Watching {
    val watching = remember(line, camera.id) { Watching() }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val isWanted = camera.isOn

    LaunchedEffect(line, camera.id, isWanted) {
        if (!isWanted) {
            return@LaunchedEffect
        }

        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            snapshotFlow { watching.isInSight && watching.side > 0 }
                .distinctUntilChanged()
                .collectLatest { isSeen ->
                    if (isSeen) {
                        watch(line, camera.id, watching)
                    }
                }
        }
    }

    val still = camera.still.takeIf { camera.isOn && watching.state?.takesStills == true }

    LaunchedEffect(line, still, camera.rotationDegrees, camera.isMirroredAcross, camera.isMirroredDown) {
        if (still == null) {
            watching.still = null
            return@LaunchedEffect
        }

        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                watching.still = line.pictures.fetch(still.address)?.let { turned(it, camera) }
                delay(still.everyMilliseconds.toLong())
            }
        }
    }

    return watching
}

private suspend fun watch(line: Line, id: String, watching: Watching) = coroutineScope {
    val tellings = Channel<Unit>(Channel.CONFLATED)
    val watch =
        line.printer.watchCamera(
            id,
            object : PrinterCameraListener {
                override fun newer() {
                    tellings.trySend(Unit)
                }
            },
        )

    try {
        launch {
            snapshotFlow { watching.side }.collect { side ->
                try {
                    watch.start(side.toUInt())
                } catch (problem: MobileException) {
                    watching.state = ShownCameraWatch(problem.message.orEmpty(), null, true, false)
                }
            }
        }

        val frames = Frames()

        for (telling in tellings) {
            val (bitmap, state) =
                withContext(Dispatchers.Default) {
                    val bitmap = watch.picture()?.let { frames.developed(it, watching.side) }

                    bitmap to watch.state()
                }

            watching.state = state

            if (bitmap != null) {
                watching.moving = Frame(bitmap)
                repeat(FRAMES_UNTIL_THE_PICTURE_BEFORE_IS_DRAWN_NO_MORE) { withFrameNanos {} }
                frames.isOnScreen(bitmap)
            } else if (!state.showsPicture) {
                watching.moving = null
            }
        }
    } finally {
        watching.moving = null
        watching.state = null
        watch.stop()
        watch.close()
    }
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
