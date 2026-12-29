package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.page.mesh.ByHandPanel
import tiller.phone.page.mesh.HeatMap
import tiller.phone.page.mesh.HeightsLegend
import tiller.phone.page.mesh.MeasurePanel
import tiller.phone.page.mesh.ProfilesPanel
import tiller.phone.part.Empty
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import uniffi.tiller_mobile.ShownFlatness

private val TALLEST_MAP = 420.dp
private val SHORTEST_MAP = 160.dp
private val AROUND_THE_MAP = 90.dp

@Composable
fun MeshPage(line: Line) {
    val mesh = line.showing.mesh

    LaunchedEffect(line) { line.ask(line.printer::readBedMesh) }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val tallest = (maxHeight - AROUND_THE_MAP).coerceIn(SHORTEST_MAP, TALLEST_MAP)

        LazyColumn(
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            line.showing.byHand?.let { byHand -> item(key = "by-hand") { ByHandPanel(byHand, line.presses) } }

            mesh.blank?.let { blank ->
                item(key = "blank") { Empty(R.drawable.icon_bed_mesh, blank.title, blank.words) }
            }

            if (mesh.rows.isNotEmpty()) {
                item(key = "map") {
                    Panel(mesh.name ?: stringResource(R.string.bed), mesh.isOld) {
                        HeatMap(mesh, tallest, line.printer::bedMeshReading)
                        HeightsLegend(mesh.scale)
                    }
                }
            }

            mesh.flatness?.let { flatness -> item(key = "flatness") { FlatnessPanel(flatness) } }

            if (mesh.measure.isNotEmpty()) {
                item(key = "measure") { MeasurePanel(mesh, line) }
            }

            if (mesh.profiles.isNotEmpty() || mesh.rows.isNotEmpty()) {
                item(key = "profiles") { ProfilesPanel(mesh, line) }
            }
        }
    }
}

@Composable
private fun FlatnessPanel(flatness: ShownFlatness) {
    Panel(stringResource(R.string.flatness)) {
        StateWords(flatness.word, flatness.tone)
        Text(flatness.headline, style = MaterialTheme.typography.titleSmall)
        flatness.findings.forEach { Text(it) }
        Text(flatness.advice)
        Quiet(flatness.rule)
    }
}
