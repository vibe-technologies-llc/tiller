package tiller.phone.page

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import tiller.phone.page.card.CameraCard
import tiller.phone.page.card.ExtrudeAndTuneCard
import tiller.phone.page.card.LightsCard
import tiller.phone.page.card.MacrosCard
import tiller.phone.page.card.MoveCard
import tiller.phone.page.card.OutputsCard
import tiller.phone.page.card.PrintCard
import tiller.phone.page.card.SpoolCard
import tiller.phone.page.card.TemperaturesCard
import tiller.phone.part.SideBySide
import tiller.phone.printer.Line
import uniffi.tiller_mobile.PrinterCard
import uniffi.tiller_mobile.ShownDashboardCard

@Composable
fun DashboardPage(line: Line, isWide: Boolean) {
    val dashboard = line.showing.dashboard

    LaunchedEffect(line) { line.ask(line.printer::readSpools) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        SideBySide(if (isWide) dashboard.first.size else null, 16.dp) {
            (dashboard.first + dashboard.second).forEach { card ->
                key(card.card) { Box { TheCard(card, line) } }
            }
        }
    }
}

@Composable
private fun TheCard(card: ShownDashboardCard, line: Line) {
    when (card.card) {
        PrinterCard.PRINT -> PrintCard(card.title, line)
        PrinterCard.CAMERA -> CameraCard(card.title, line)
        PrinterCard.EXTRUDE_AND_TUNE -> ExtrudeAndTuneCard(card.title, line)
        PrinterCard.OUTPUTS -> OutputsCard(card.title, line)
        PrinterCard.LIGHTS -> LightsCard(card.title, line)
        PrinterCard.TEMPERATURES -> TemperaturesCard(card.title, line)
        PrinterCard.MOVES -> MoveCard(card.title, line)
        PrinterCard.MACROS -> MacrosCard(card.title, line)
        PrinterCard.SPOOL -> SpoolCard(line)
    }
}
