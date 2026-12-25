package tiller.phone.page.settings

import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.page.machine.OpenRow
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint

@Composable
fun SettingsPage(line: Line, desk: Desk) {
    val sections = rememberSaveableStateHolder()
    val system = LocalOnBackPressedDispatcherOwner.current?.onBackPressedDispatcher
    var open by rememberSaveable { mutableStateOf<Section?>(null) }
    val offered = offeredSections(line)
    val shown = open?.takeIf { it in offered }

    LaunchedEffect(line) {
        line.ask(line.printer::readSettings)
        line.ask(line.printer::readReceivers)
        line.ask(line.printer::readSpools)
        line.ask(line.printer::readUsers)
    }
    BackHandler(shown != null) { open = null }

    if (shown == null) {
        SectionList(line, desk, offered) { open = it }
        return
    }

    sections.SaveableStateProvider(shown.name) {
        key(shown) {
            SectionScreen(sectionTitle(shown, line, desk), { system?.onBackPressed() }) {
                SectionBody(shown, line, desk) { open = null }
            }
        }
    }
}

@Composable
private fun SectionList(line: Line, desk: Desk, offered: List<Section>, onOpen: (Section) -> Unit) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp)) {
        offered.forEach { section ->
            OpenRow({ onOpen(section) }) {
                Text(sectionTitle(section, line, desk), style = MaterialTheme.typography.titleSmall)
            }
            HorizontalDivider(color = LocalPaint.current.border)
        }
    }
}

@Composable
private fun SectionScreen(title: String, onBack: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.padding(start = 4.dp, end = 16.dp, top = 4.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            PressButton(stringResource(R.string.back), onBack, look = Look.BARE)
            Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
        }
        val scroll = rememberScrollState()

        CompositionLocalProvider(LocalSectionScroll provides scroll) {
            Column(
                Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
                Arrangement.spacedBy(16.dp),
                content = content,
            )
        }
    }
}
