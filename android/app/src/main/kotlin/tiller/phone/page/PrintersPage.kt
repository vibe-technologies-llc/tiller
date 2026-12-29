package tiller.phone.page

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.page.printer.PrinterForm
import tiller.phone.page.settings.LookChoice
import tiller.phone.page.settings.ThemeChoices
import tiller.phone.part.Empty
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.shell.Asking
import tiller.phone.store.SavedPrinter

private const val A_NEW_ONE = ""

@Composable
fun PrintersPage(desk: Desk, onOpened: () -> Unit) {
    val printers = desk.kept.printers
    var form by rememberSaveable { mutableStateOf<String?>(null) }
    var removing by rememberSaveable { mutableStateOf<String?>(null) }

    BackHandler(form != null) { form = null }

    form?.let { id ->
        PrinterForm(desk, printers.find { it.id == id }, { form = null }) {
            form = null
            onOpened()
        }
        return
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        Arrangement.spacedBy(16.dp),
    ) {
        Text(
            stringResource(R.string.all_printers),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        WhatIsWrong(desk)

        if (printers.size > 1) {
            desk.line?.let { Quiet(stringResource(R.string.stop_is_for, it.printer.name())) }
        }

        printers.forEach { printer ->
            SavedCard(
                printer,
                isOpen = printer.id == desk.line?.saved?.id,
                place = desk.line?.takeIf { it.saved.id == printer.id }?.showing?.standing?.place?.words,
                onOpen = {
                    desk.open(printer)
                    onOpened()
                },
                onChange = { form = printer.id },
                onRemove = { removing = printer.id },
            )
        }

        if (printers.isEmpty()) {
            Empty(R.drawable.icon_printer, stringResource(R.string.no_printer), stringResource(R.string.no_printer_words))
        }

        if (!desk.cannotBeRead) {
            PressButton(stringResource(R.string.add_a_printer), { form = A_NEW_ONE }, look = Look.PRIMARY)
        }

        LookChoice(desk)
        desk.line?.let { ThemeChoices(it, desk) }
    }

    printers.find { it.id == removing }?.let { printer ->
        Asking(
            stringResource(R.string.remove_printer, printer.name),
            stringResource(R.string.remove_words),
            stringResource(R.string.remove),
            stringResource(R.string.cancel),
            onYes = {
                removing = null
                desk.remove(printer)
            },
            onNo = { removing = null },
        )
    }
}

@Composable
private fun WhatIsWrong(desk: Desk) {
    desk.troubleOfOpening?.let { Quiet(it) }
    desk.line?.troubleOfSignIn?.let { Quiet(it) }
    desk.line?.troubleOfConnecting?.let { Quiet(it) }

    if (desk.cannotBeRead) {
        Panel(stringResource(R.string.unread)) {
            Quiet(stringResource(R.string.unread_words))
            PressButton(stringResource(R.string.start_anew), desk::startANewList)
        }
    } else if (desk.isNotSaved) {
        Quiet(stringResource(R.string.not_saved))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SavedCard(
    printer: SavedPrinter,
    isOpen: Boolean,
    place: String?,
    onOpen: () -> Unit,
    onChange: () -> Unit,
    onRemove: () -> Unit,
) {
    Panel(printer.name) {
        Quiet(printer.address)
        printer.away?.takeIf { it != printer.address }?.let { Quiet(it) }
        place?.takeIf { printer.away != null }?.let { Quiet(it) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            PressButton(
                stringResource(if (isOpen) R.string.open_now else R.string.open),
                onOpen,
                look = if (isOpen) Look.PLAIN else Look.PRIMARY,
                spoken = stringResource(R.string.open_printer, printer.name),
            )
            PressButton(
                stringResource(R.string.change),
                onChange,
                spoken = stringResource(R.string.change_printer, printer.name),
            )
            PressButton(
                stringResource(R.string.remove),
                onRemove,
                look = Look.DANGER,
                spoken = stringResource(R.string.remove_printer, printer.name),
            )
        }
    }
}
