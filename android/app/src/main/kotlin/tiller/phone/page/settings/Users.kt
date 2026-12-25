package tiller.phone.page.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import tiller.phone.part.ActionButton
import tiller.phone.part.KeptOffScreenshots
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.copySecret
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterUserForm
import uniffi.tiller_mobile.PrinterUserText

@Composable
fun UsersSection(line: Line) {
    var editing by rememberSaveable { mutableStateOf<PrinterUserForm?>(null) }

    editing?.let { which ->
        UserEditor(line, which) {
            line.forms.drop(userKey(which))
            editing = null
        }
        return
    }

    val users = line.showing.users ?: return

    users.unprotected?.let { Quiet(it) }
    users.problem?.let { Quiet(it) }
    users.empty?.let { Quiet(it) }
    users.rows.forEach { row ->
        Column {
            Text(row.title)
            row.created?.let { Quiet(it) }
            Deeds { NamedDeed(row.remove, row.name, line) }
        }
        HorizontalDivider(color = LocalPaint.current.border)
    }
    PressButton(users.add.label, { editing = PrinterUserForm.ADD }, look = Look.PRIMARY, refused = users.add.refused)
    PressButton(
        users.changePassword.label,
        { editing = PrinterUserForm.PASSWORD },
        refused = users.changePassword.refused,
    )
    users.changePassword.refused?.let { Quiet(it) }
    ApiKey(line)
}

@Composable
private fun ApiKey(line: Line) {
    val holder = line.forms.held(API_KEY, line.printer::apiKey) ?: return
    val typing = rememberTyping()
    val shown = remember(holder, typing.count, line.showing.settingsRead, line.showing.users) { holder.shown() }
    val key = if (shown.isVisible) holder.revealed() else null
    val context = LocalContext.current
    var copied by remember { mutableStateOf<Boolean?>(null) }

    DisposableEffect(holder) { onDispose { line.forms.drop(API_KEY) } }

    key?.let {
        KeptOffScreenshots()
        Text(it, style = Figures)
    }
    PressButton(
        shown.toggleLabel,
        {
            copied = null

            if (shown.isVisible) {
                holder.hide()
                typing.changed()
            } else {
                line.answer(holder::show) { typing.changed() }
            }
        },
        refused = null,
    )
    key?.let { secret ->
        PressButton(shown.copyLabel, { copied = copySecret(context, shown.copyLabel, secret) })
    }
    copied?.let { Quiet(if (it) shown.copiedLabel else shown.notCopiedLabel) }
    ActionButton(shown.renew, line.presses)
}

private const val API_KEY = "api-key"

private fun userKey(which: PrinterUserForm) = "user:${which.name}"

@Composable
private fun UserEditor(line: Line, which: PrinterUserForm, onClose: () -> Unit) {
    val form = line.forms.held(userKey(which)) { line.printer.newUserForm(which) } ?: return
    val typing = rememberTyping()
    val shown = shownAs(line, typing) { form.shown() }

    OverTheList(onClose)
    ClosedOnceKept(shown.isKept, onClose)

    Text(shown.title, style = MaterialTheme.typography.titleSmall)
    shown.unprotected?.let { Quiet(it) }

    val field: @Composable (String, PrinterUserText, Boolean) -> Unit = { label, slot, isSecret ->
        key(slot) {
            if (isSecret) {
                TypedSecret(label, typing, { form.text(slot) }, { form.typeText(slot, it) })
            } else {
                TypedField(label, typing, { form.text(slot) }, { form.typeText(slot, it) })
            }
        }
    }

    field(shown.firstLabel, PrinterUserText.FIRST, shown.firstIsSecret)
    field(shown.newLabel, PrinterUserText.NEW, true)
    field(shown.againLabel, PrinterUserText.AGAIN, true)
    shown.stays?.let { Quiet(it) }
    FormButtons(shown.backLabel, shown.saveLabel, shown.problem, shown.isWaiting, onClose) {
        save(line, typing, form::save)
    }
}
