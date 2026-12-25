package tiller.phone.page.mesh

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import tiller.phone.R
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownMesh

@Composable
fun MeasurePanel(mesh: ShownMesh, line: Line) {
    var name by rememberSaveable { mutableStateOf("") }
    val paint = LocalPaint.current

    Panel(stringResource(R.string.measure)) {
        mesh.progress?.let { progress ->
            Quiet(progress.words)
            progress.share?.let { share ->
                LinearProgressIndicator(
                    progress = { share.toFloat().coerceIn(0f, 1f) },
                    Modifier.fillMaxWidth().semantics { contentDescription = progress.words },
                    color = paint.accent,
                    trackColor = paint.border,
                )
            }
        }

        Field(stringResource(R.string.keep_it_as), name, { name = it }, example = "default")

        mesh.measure.forEach { way ->
            PressButton(
                if (mesh.measure.size > 1) way.name else way.button.label,
                { line.presses.press(measureAs(way.button.action, name)) },
                Modifier.fillMaxWidth(),
                Look.PRIMARY,
                spoken = way.button.label,
                refused = way.button.refused,
            )
        }

        mesh.measure.mapNotNull { it.button.refused }.distinct().forEach { Quiet(it) }
    }
}
