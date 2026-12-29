package tiller.phone.page.history

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import tiller.phone.page.settings.TypedField
import tiller.phone.page.settings.TypedSecret
import tiller.phone.page.settings.Typing
import tiller.phone.page.settings.rememberTyping
import tiller.phone.page.settings.shownAs
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import uniffi.tiller_mobile.PrinterPrintImport
import uniffi.tiller_mobile.ShownPrintImport

private const val IMPORT = "import of prints"

@Composable
fun ImportSheet(line: Line, onDone: () -> Unit) {
    val form = line.forms.held(IMPORT) { line.printer.newPrintImport() } ?: return
    val typing = rememberTyping()
    val shown = shownAs(line, typing) { form.shown() }
    val close = {
        line.forms.drop(IMPORT)
        onDone()
    }

    Sheet(shown.title, close) {
        when (val came = shown.came) {
            null -> ImportFields(form, shown, typing, close)

            else -> {
                came.forEach { Text(it, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
                PressButton(shown.closeLabel, close, Modifier.fillMaxWidth(), Look.PRIMARY)
            }
        }
    }
}

@Composable
private fun ImportFields(form: PrinterPrintImport, shown: ShownPrintImport, typing: Typing, onBack: () -> Unit) {
    val send = {
        form.send()
        typing.changed()
    }

    Quiet(shown.about)
    TypedField(
        shown.addressLabel,
        typing,
        form::address,
        form::typeAddress,
        example = shown.addressExample,
        problem = shown.problem,
        keyboard = KeyboardType.Uri,
        onEnter = send,
    )
    Quiet(shown.addressHelp)
    TypedSecret(shown.apiKeyLabel, typing, form::apiKey, form::typeApiKey)
    Quiet(shown.apiKeyHelp)

    if (shown.isWaiting) {
        LinearProgressIndicator(Modifier.fillMaxWidth())
    }

    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        PressButton(shown.backLabel, onBack, Modifier.weight(1f))
        PressButton(shown.sendLabel, send, Modifier.weight(1f), Look.PRIMARY)
    }
}
