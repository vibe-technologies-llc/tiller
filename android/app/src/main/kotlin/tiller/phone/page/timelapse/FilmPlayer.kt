package tiller.phone.page.timelapse

import android.graphics.SurfaceTexture
import android.media.MediaPlayer
import android.view.Surface
import android.view.TextureView
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import java.io.File
import java.io.IOException
import tiller.phone.R
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet

private const val SHARE_OF_THE_SCREEN = 0.3f
private const val WIDE = 16f / 9f

private class Projector(private val file: File, private var from: Int) : TextureView.SurfaceTextureListener {
    var isPlaying by mutableStateOf(false)
        private set

    var hasFailed by mutableStateOf(false)
        private set

    var shape by mutableFloatStateOf(WIDE)
        private set

    private var player: MediaPlayer? = null
    private var isReady = false
    private var isToPlay = true

    fun playOrPause() {
        val ready = player?.takeIf { isReady } ?: return

        isToPlay = !ready.isPlaying

        if (isToPlay) {
            ready.start()
        } else {
            ready.pause()
        }

        isPlaying = ready.isPlaying
    }

    fun startOver() {
        val ready = player?.takeIf { isReady } ?: return

        ready.seekTo(0)
        ready.start()
        isToPlay = true
        isPlaying = true
    }

    fun pause() {
        isToPlay = false
        player?.takeIf { isReady && it.isPlaying }?.pause()
        isPlaying = false
    }

    fun place(): Int = player?.takeIf { isReady }?.currentPosition ?: from

    fun release() {
        from = place()
        isReady = false
        isPlaying = false
        player?.release()
        player = null
    }

    override fun onSurfaceTextureAvailable(texture: SurfaceTexture, width: Int, height: Int) {
        val made = MediaPlayer()
        val surface = Surface(texture)

        player = made
        made.setOnVideoSizeChangedListener { _, wide, high ->
            if (wide > 0 && high > 0) {
                shape = wide.toFloat() / high
            }
        }
        made.setOnPreparedListener {
            isReady = true
            it.setVolume(0f, 0f)
            it.seekTo(from)

            if (isToPlay) {
                it.start()
            }

            isPlaying = isToPlay
        }
        made.setOnCompletionListener { isPlaying = false }
        made.setOnErrorListener { _, _, _ ->
            hasFailed = true
            true
        }

        try {
            made.setDataSource(file.path)
            made.setSurface(surface)
            made.prepareAsync()
        } catch (_: IOException) {
            hasFailed = true
        } finally {
            surface.release()
        }
    }

    override fun onSurfaceTextureSizeChanged(texture: SurfaceTexture, width: Int, height: Int) = Unit

    override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean {
        release()
        return true
    }

    override fun onSurfaceTextureUpdated(texture: SurfaceTexture) = Unit
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FilmPlayer(file: File) {
    var place by rememberSaveable(file.name) { mutableIntStateOf(0) }
    val projector = remember(file) { Projector(file, place) }
    val screen = LocalWindowInfo.current.containerSize.height
    val tallest = with(LocalDensity.current) { (screen * SHARE_OF_THE_SCREEN).toDp() }
    val described = stringResource(R.string.the_video)

    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) {
        place = projector.place()
        projector.pause()
    }
    DisposableEffect(projector) { onDispose { projector.release() } }

    if (projector.hasFailed) {
        Quiet(stringResource(R.string.video_cannot_be_played))
        return
    }

    Box(Modifier.fillMaxWidth(), Alignment.Center) {
        AndroidView(
            factory = { TextureView(it).apply { surfaceTextureListener = projector } },
            modifier =
                Modifier.heightIn(max = tallest.coerceAtLeast(96.dp)).aspectRatio(projector.shape).semantics {
                    contentDescription = described
                },
        )
    }

    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PressButton(
            stringResource(if (projector.isPlaying) R.string.pause else R.string.play),
            projector::playOrPause,
        )
        PressButton(stringResource(R.string.from_the_start), projector::startOver)
    }
}
