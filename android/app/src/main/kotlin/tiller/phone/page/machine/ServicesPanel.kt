package tiller.phone.page.machine

import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import tiller.phone.R
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.SheetButton
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownService

@Composable
fun ServicesPanel(services: List<ShownService>, line: Line) {
    var openName by rememberSaveable { mutableStateOf<String?>(null) }

    Panel(stringResource(R.string.services)) {
        if (services.isEmpty()) {
            Quiet(stringResource(R.string.no_service))
        }

        services.forEachIndexed { index, service ->
            if (index > 0) {
                HorizontalDivider(color = LocalPaint.current.border)
            }

            OpenRow({ openName = service.name }) {
                Text(service.name)
                About(service.about)
                StateWords(service.headline, service.tone)
            }
        }
    }

    services.find { it.name == openName }?.let { service -> ServiceSheet(service, line) { openName = null } }
}

@Composable
private fun ServiceSheet(service: ShownService, line: Line, onDone: () -> Unit) {
    Sheet(service.name, onDone) {
        About(service.about)
        StateWords(service.headline, service.tone)
        service.buttons.forEach { SheetButton(it, line.presses, onDone) }
    }
}

@Composable
private fun About(words: String) {
    if (words.isNotEmpty()) {
        Quiet(words)
    }
}
