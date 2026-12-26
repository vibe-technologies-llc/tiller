package tiller.phone.page

import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.page.viewer.Controls
import tiller.phone.page.viewer.NothingOpen
import tiller.phone.page.viewer.OptionsSheet
import tiller.phone.page.viewer.Toolpaths
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import uniffi.tiller_mobile.ShownOpenFile

private val SHORTEST_PICTURE = 200.dp
private val TALLEST_PICTURE = 560.dp
private const val OF_THE_HEIGHT = 0.62f
private val NARROWEST_SIDEWAYS = 480.dp
private val BESIDE_THE_PICTURE = 280.dp

@Composable
fun ViewerPage(line: Line) {
    val viewed = line.showing.viewer
    var isChoosing by rememberSaveable { mutableStateOf(false) }
    val activity = LocalActivity.current

    LaunchedEffect(line) { line.ask { line.printer.viewFile(line.printer.viewer().path) } }
    DisposableEffect(line) {
        onDispose {
            if (activity?.isChangingConfigurations != true) {
                line.stopReadingToolpaths()
                line.ask { line.printer.closePicture() }
            }
        }
    }

    val open = viewed.open

    if (open == null) {
        viewed.blank?.let { NothingOpen(it, line) }
        return
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        if (maxWidth > maxHeight && maxWidth >= NARROWEST_SIDEWAYS) {
            Row(Modifier.fillMaxSize()) {
                Toolpaths(line, open.spoken, Modifier.weight(1f).fillMaxHeight().padding(8.dp))
                Column(
                    Modifier.width(BESIDE_THE_PICTURE).fillMaxHeight().verticalScroll(rememberScrollState()).padding(8.dp),
                    Arrangement.spacedBy(8.dp),
                ) {
                    Name(open, viewed.isOld)
                    Controls(open, viewed, line) { isChoosing = true }
                }
            }
        } else {
            val height = (maxHeight * OF_THE_HEIGHT).coerceIn(SHORTEST_PICTURE, TALLEST_PICTURE)

            Column(
                Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(12.dp),
                Arrangement.spacedBy(8.dp),
            ) {
                Name(open, viewed.isOld)
                Toolpaths(line, open.spoken, Modifier.fillMaxWidth().height(height))
                Controls(open, viewed, line) { isChoosing = true }
            }
        }
    }

    if (isChoosing) {
        OptionsSheet(open, line) { isChoosing = false }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Name(open: ShownOpenFile, isOld: Boolean) {
    Column(Modifier.fillMaxWidth()) {
        FlowRow(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                open.name,
                Modifier.padding(end = if (isOld) 12.dp else 0.dp).semantics { heading() },
                style = MaterialTheme.typography.titleSmall,
            )

            if (isOld) {
                Quiet(
                    stringResource(R.string.not_up_to_date),
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                )
            }
        }

        if (open.folder.isNotEmpty()) {
            Quiet(open.folder)
        }
    }
}
