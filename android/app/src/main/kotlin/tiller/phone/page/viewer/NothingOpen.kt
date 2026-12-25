package tiller.phone.page.viewer

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import tiller.phone.R
import tiller.phone.part.Empty
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownReading
import uniffi.tiller_mobile.ShownViewerBlank
import uniffi.tiller_mobile.ShownViewerOffer

@Composable
fun NothingOpen(blank: ShownViewerBlank, line: Line) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Empty(R.drawable.icon_viewer, blank.title, blank.words) {
            blank.reading?.let { Reading(it, line) }
            blank.load?.let { Offer(it, line, Look.PRIMARY) }
        }
    }
}

@Composable
private fun Reading(reading: ShownReading, line: Line) {
    val paint = LocalPaint.current
    val described = Modifier.fillMaxWidth().semantics { contentDescription = reading.words }
    val share = reading.fraction

    Quiet(reading.words)

    if (share == null) {
        LinearProgressIndicator(described, color = paint.accent, trackColor = paint.border)
    } else {
        LinearProgressIndicator(progress = { share.toFloat() }, described, color = paint.accent, trackColor = paint.border)
    }

    PressButton(reading.stopLabel, line::stopReadingToolpaths)
}

@Composable
fun Offer(offer: ShownViewerOffer, line: Line, look: Look = Look.PLAIN) {
    PressButton(
        offer.label,
        { if (offer.refused == null) line.loadToolpaths(offer.path) },
        look = look,
        refused = offer.refused,
    )
    offer.refused?.let { Quiet(it) }
}
