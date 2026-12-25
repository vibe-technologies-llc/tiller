package tiller.phone.page

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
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
import tiller.phone.part.Choice
import tiller.phone.part.Empty
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.shell.Asking
import tiller.phone.store.SavedPrinter
import tiller.phone.theme.Words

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

        HowItLooks(desk)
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

@Composable
private fun SavedCard(
    printer: SavedPrinter,
    isOpen: Boolean,
    onOpen: () -> Unit,
    onChange: () -> Unit,
    onRemove: () -> Unit,
) {
    Panel(printer.name) {
        Quiet(printer.address)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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

@Composable
private fun HowItLooks(desk: Desk) {
    val isDarkAround = isSystemInDarkTheme()
    val choices = remember(desk.lookChanged) { desk.look.choices() }
    val chosen = choices.indexOfFirst { it.isOn }

    Choice(
        desk.look.title(),
        choices.map { it.label },
        chosen,
        { desk.choose(it, isDarkAround) },
        style = Words.bodyMedium,
    )
    choices.getOrNull(chosen)?.let { Quiet(it.words) }
}
