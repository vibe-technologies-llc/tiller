package tiller.phone.page.mesh

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterMeshDeed
import uniffi.tiller_mobile.ShownMesh
import uniffi.tiller_mobile.ShownProfile

@Composable
fun ProfilesPanel(mesh: ShownMesh, line: Line) {
    var name by rememberSaveable { mutableStateOf("") }

    Panel(stringResource(R.string.profiles)) {
        mesh.profiles.forEachIndexed { index, profile ->
            if (index > 0) {
                HorizontalDivider(color = LocalPaint.current.border)
            }

            Profile(profile, mesh, line)
        }

        Field(stringResource(R.string.save_the_loaded_mesh_as), name, { name = it })
        PressButton(
            stringResource(R.string.save),
            { line.presses.press(PrinterAction.Mesh(PrinterMeshDeed.SaveAs(name))) },
            Modifier.fillMaxWidth(),
        )

        mesh.unsaved?.let { words ->
            Quiet(words)
            ActionButton(mesh.save, line.presses, Modifier.fillMaxWidth())
            mesh.save.refused?.let { Quiet(it) }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Profile(profile: ShownProfile, mesh: ShownMesh, line: Line) {
    val loading = if (profile.isLoaded) mesh.clear else profile.load

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
            Text(profile.name, Modifier.weight(1f))
            profile.range?.let { Text(it, style = Figures) }
        }

        if (profile.isLoaded) {
            Quiet(stringResource(R.string.loaded))
        }

        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton(loading, line.presses, spoken = "${loading.label} ${profile.name}")
            ActionButton(
                profile.remove,
                line.presses,
                look = Look.DANGER,
                spoken = "${profile.remove.label} ${profile.name}",
            )
        }

        profile.remove.refused?.let { Quiet(it) }
    }
}
