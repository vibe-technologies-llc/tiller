package tiller.phone.page.card

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import tiller.phone.page.CameraPicture
import tiller.phone.page.rememberWatching
import tiller.phone.part.Panel
import tiller.phone.printer.Line

@Composable
fun CameraCard(title: String, line: Line) {
    val camera = line.showing.cameras.cameras.firstOrNull()

    LaunchedEffect(line) { line.ask(line.printer::readCameras) }

    if (camera != null) {
        Panel(camera.name.ifEmpty { title }) { CameraPicture(camera, rememberWatching(camera, line)) }
    }
}
