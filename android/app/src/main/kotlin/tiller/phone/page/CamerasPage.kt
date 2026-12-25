package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Empty
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import uniffi.tiller_mobile.ShownBlank
import uniffi.tiller_mobile.ShownCameraCard
import uniffi.tiller_mobile.ShownOfferedCamera

@Composable
fun CamerasPage(line: Line) {
    val cameras = line.showing.cameras
    val offered = cameras.offered + listOfNotNull(cameras.testPicture)

    LaunchedEffect(line) { line.ask(line.printer::readCameras) }

    LazyVerticalGrid(
        GridCells.Adaptive(300.dp),
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        cameras.blank?.let { blank -> item(key = "blank") { NoCamera(blank, line) } }
        items(cameras.cameras, key = ShownCameraCard::id) { CameraTile(it, line) }
        items(offered, key = ShownOfferedCamera::name) { OfferedTile(it, line) }
    }
}

@Composable
private fun NoCamera(blank: ShownBlank, line: Line) {
    Empty(R.drawable.icon_cameras, blank.title, blank.words) {
        if (blank.canTryAgain) {
            PressButton(stringResource(R.string.try_again), { line.ask(line.printer::readCamerasAgain) })
        }
    }
}

@Composable
private fun CameraTile(camera: ShownCameraCard, line: Line) {
    Panel(camera.name) {
        val watching = rememberWatching(camera, line)

        CameraPicture(camera, watching)
        StateWords(camera.state, camera.tone)
        watching.trouble(camera)?.let { Quiet(it) }
        camera.switch?.let { ActionButton(it, line.presses) }
    }
}

@Composable
private fun OfferedTile(offered: ShownOfferedCamera, line: Line) {
    Panel(offered.name) {
        Quiet(offered.words)
        ActionButton(offered.button, line.presses)
    }
}
