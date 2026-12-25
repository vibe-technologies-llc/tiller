package tiller.phone.page.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp
import tiller.phone.part.ActionButton
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.printer.Line
import uniffi.tiller_mobile.ShownButton

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Deeds(content: @Composable FlowRowScope.() -> Unit) =
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        content = content,
    )

@Composable
fun NamedDeed(button: ShownButton, of: String, line: Line, look: Look = Look.BARE, label: String = button.label) =
    ActionButton(button, line.presses, label = label, look = look, spoken = spokenOf(label, of))

@Composable
fun OpenDeed(label: String, of: String, onOpen: () -> Unit) =
    PressButton(label, onOpen, look = Look.BARE, spoken = spokenOf(label, of))

fun spokenOf(label: String, of: String) = if (of in label) label else "$label $of"
