package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.page.machine.DevicesPanel
import tiller.phone.page.machine.EndstopsPanel
import tiller.phone.page.machine.LoadPanel
import tiller.phone.page.machine.LogsPanel
import tiller.phone.page.machine.PowerPanel
import tiller.phone.page.machine.ServicesPanel
import tiller.phone.page.machine.UpdatesPanel
import tiller.phone.part.ActionButton
import tiller.phone.part.Empty
import tiller.phone.part.Facts
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.StateWords
import tiller.phone.printer.Line
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterMachineDeed
import uniffi.tiller_mobile.ShownBlank
import uniffi.tiller_mobile.ShownMachine

@Composable
fun MachinePage(line: Line) {
    val machine = line.showing.machine

    LaunchedEffect(line) { line.ask(line.printer::readMachine) }

    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        machine.blank?.let { blank -> item(key = "blank") { NoComputer(blank, line) } }
        machine.notes.forEachIndexed { index, note ->
            item(key = "note $index") { Panel(note.title) { StateWords(note.words, note.tone) } }
        }
        item(key = "computer") { Computer(machine, line) }

        if (machine.load.isNotEmpty()) {
            item(key = "load") { LoadPanel(machine.load) }
        }

        machine.services?.let { services -> item(key = "services") { ServicesPanel(services, line) } }
        machine.power?.takeIf { it.isNotEmpty() }?.let { devices ->
            item(key = "power") { PowerPanel(devices, line) }
        }
        item(key = "endstops") { EndstopsPanel(machine.endstops, machine.askEndstops, line) }
        machine.logs?.let { logs -> item(key = "logs") { LogsPanel(logs, line) } }

        if (machine.devices.isNotEmpty() || machine.can.isNotEmpty()) {
            item(key = "devices") { DevicesPanel(machine.devices, machine.can, line) }
        }

        machine.updates?.let { updates -> item(key = "updates") { UpdatesPanel(updates, line) } }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Computer(machine: ShownMachine, line: Line) {
    Panel(machine.about?.title ?: stringResource(R.string.this_computer)) {
        machine.about?.let { Facts(it.facts) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            machine.computerButtons.forEach { button ->
                val isShuttingDown = button.action == PrinterAction.Machine(PrinterMachineDeed.ShutDown)

                ActionButton(button, line.presses, look = if (isShuttingDown) Look.DANGER else Look.PLAIN)
            }
        }
    }
}

@Composable
private fun NoComputer(blank: ShownBlank, line: Line) {
    Empty(R.drawable.icon_machine, blank.title, blank.words) {
        if (blank.canTryAgain) {
            PressButton(stringResource(R.string.try_again), { line.ask(line.printer::readMachineAgain) })
        }
    }
}
