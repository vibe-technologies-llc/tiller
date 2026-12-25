package tiller.phone.shell

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.theme.LocalPaint

private const val SHADE = 0.7f
private val CRAMPED = 160.dp

class Layer(val content: @Composable () -> Unit)

class Overlays {
    val layers = mutableStateListOf<Layer>()
}

val LocalOverlays = staticCompositionLocalOf<Overlays> { error("no shell around") }

@Composable
fun Sheet(title: String, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val overlays = LocalOverlays.current
    val titleNow by rememberUpdatedState(title)
    val dismissNow by rememberUpdatedState(onDismiss)
    val contentNow by rememberUpdatedState(content)
    val layer = remember { Layer { SheetInside(titleNow, { dismissNow() }) { contentNow() } } }

    DisposableEffect(overlays, layer) {
        overlays.layers += layer
        onDispose { overlays.layers -= layer }
    }
}

@Composable
fun OverlayHost(overlays: Overlays) {
    overlays.layers.forEach { layer -> key(layer) { layer.content() } }
}

@Composable
private fun SheetInside(title: String, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val paint = LocalPaint.current

    BackHandler(onBack = onDismiss)

    BoxWithConstraints(
        Modifier.fillMaxSize().background(paint.ground.copy(alpha = SHADE)).pointerInput(Unit) {
            detectTapGestures { onDismiss() }
        },
        Alignment.BottomCenter,
    ) {
        val isCramped = maxHeight < CRAMPED

        Surface(
            Modifier.padding(if (isCramped) 0.dp else 12.dp)
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .pointerInput(Unit) { detectTapGestures {} }
                .semantics { paneTitle = title },
            shape = MaterialTheme.shapes.medium,
            color = paint.panel,
            contentColor = paint.text,
            border = BorderStroke(1.dp, paint.border),
        ) {
            Column(
                Modifier.verticalScroll(rememberScrollState()).padding(if (isCramped) 8.dp else 16.dp),
                Arrangement.spacedBy(12.dp),
            ) {
                if (!isCramped) {
                    Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                }

                content()
            }
        }
    }
}
