package tiller.phone.page.settings

import android.content.Context
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import tiller.phone.part.ActionButton
import tiller.phone.part.Choice
import tiller.phone.part.HeldSwitch
import tiller.phone.part.KeptOffScreenshots
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SwitchRow
import tiller.phone.part.copySecret
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import tiller.phone.theme.Words
import uniffi.tiller_mobile.PrinterReceiverText
import uniffi.tiller_mobile.ShownReceiver
import uniffi.tiller_mobile.ShownReceiverCode
import uniffi.tiller_mobile.ShownReceiverField
import uniffi.tiller_mobile.ShownReceiverForm
import uniffi.tiller_mobile.ShownReceiverTest

private const val NEW = ""

@Composable
fun NoticesSection(line: Line) {
    var editing by rememberSaveable { mutableStateOf<String?>(null) }

    editing?.let { id ->
        ReceiverEditor(line, id) {
            line.forms.drop(receiverKey(id))
            editing = null
        }
        return
    }

    line.showing.receiverCode?.let { code ->
        CodeScreen(line, code)
        return
    }

    val card = line.showing.receivers ?: return

    Quiet(card.about)
    card.problem?.let {
        Quiet(it)
        PressButton(card.tryAgainLabel, { line.ask(line.printer::readReceiversAgain) }, look = Look.BARE)
    }
    card.nothing?.let { Quiet(it) }
    card.rows.forEach { row ->
        Receiver(row, line) { editing = row.id }
        HorizontalDivider(color = LocalPaint.current.border)
    }

    if (card.nothing != null) {
        ActionButton(card.setUp, line.presses, look = Look.PRIMARY)
    }

    PressButton(card.anotherLabel, { editing = NEW }, refused = card.setUp.refused)
}

@Composable
private fun Receiver(row: ShownReceiver, line: Line, onChange: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(row.name)
        Quiet("${row.service}, ${row.leadsTo}")
        Quiet(row.words)
        HeldSwitch(row.name, row.isOn, row.switch, line.presses)
        Deeds {
            NamedDeed(row.test, row.name, line, Look.PLAIN)
            OpenDeed(row.changeLabel, row.name, onChange)
            NamedDeed(row.remove, row.name, line)
        }
        Tested(row.tested)
    }
}

@Composable
private fun Tested(tested: ShownReceiverTest?) {
    tested ?: return

    val paint = LocalPaint.current

    Text(tested.words, color = if (tested.isTrouble) paint.danger else paint.muted)
}

@Composable
private fun CodeScreen(line: Line, code: ShownReceiverCode) {
    var isIphone by rememberSaveable { mutableStateOf(false) }
    var copied by rememberSaveable { mutableStateOf<Boolean?>(null) }
    val phone = if (isIphone) code.iphone else code.android
    val context = LocalContext.current
    val browser = LocalUriHandler.current
    val forget = { line.ask(line.printer::forgetTheCode) }

    KeptOffScreenshots()
    ForgottenOnLeaving(forget)
    GivenUpByGoingBack(forget)

    Text(code.title, style = MaterialTheme.typography.titleSmall)
    Text(code.install)
    Choice(
        code.phoneLabel,
        listOf(code.android.name, code.iphone.name),
        if (isIphone) 1 else 0,
        { isIphone = it == 1 },
        style = Words.bodyMedium,
    )
    Text(phone.words)
    phone.picture?.let { QrPicture(it, code.pictureSpoken) }
    Quiet(code.addressLabel)
    Text(code.address, style = Figures)
    Deeds {
        PressButton(code.copyLabel, { copied = copy(context, code) })
        PressButton(code.openLabel, { opened(browser::openUri, phone.opens) })
    }
    copied?.let { Quiet(if (it) code.copiedLabel else code.notCopiedLabel) }
    code.ownServer?.let { Quiet(it) }
    code.warnings.forEach { Quiet(it) }
    code.test?.let { ActionButton(it, line.presses) }
    Tested(code.tested)
    Quiet(code.onlyNow)
    PressButton(code.closeLabel, { forget() }, look = Look.PRIMARY)
}

private fun copy(context: Context, code: ShownReceiverCode) = copySecret(context, code.addressLabel, code.address)

private fun opened(open: (String) -> Unit, address: String) =
    try {
        open(address)
    } catch (_: IllegalArgumentException) {}

@Composable
private fun ForgottenOnLeaving(forget: () -> Unit) {
    val activity = LocalActivity.current

    DisposableEffect(Unit) {
        onDispose {
            if (activity?.isChangingConfigurations != true) {
                forget()
            }
        }
    }
}

private fun receiverKey(id: String) = "receiver:$id"

@Composable
private fun ReceiverEditor(line: Line, id: String, onClose: () -> Unit) {
    val form =
        line.forms.held(receiverKey(id)) {
            if (id == NEW) line.printer.newReceiver() else line.printer.changeReceiver(id)
        }

    if (form == null) {
        ClosedOnceKept(true, onClose)
        return
    }

    val typing = rememberTyping()
    val shown = shownAs(line, typing) { form.shown() }
    val typed: @Composable (ShownReceiverField) -> Unit = { field ->
        key(field.slot) {
            if (field.isSecret) {
                TypedSecret(
                    field.label,
                    typing,
                    { form.text(field.slot) },
                    { form.typeText(field.slot, it) },
                    field.problem,
                    field.example,
                )
            } else {
                TypedField(
                    field.label,
                    typing,
                    { form.text(field.slot) },
                    { form.typeText(field.slot, it) },
                    example = field.example,
                    problem = field.problem,
                    keyboard = keyboardFor(field.slot),
                )
            }
        }
        field.help?.let { Quiet(it) }
    }

    GivenUpByGoingBack(onClose)
    ClosedOnceKept(shown.isKept, onClose)

    ReceiverFields(shown, typed, typing, form::chooseService, form::tickEvent, form::setQuiet, form::choosePicture)
    FormButtons(shown.backLabel, shown.saveLabel, shown.refused, shown.isWaiting, onClose) {
        save(line, typing, form::save)
    }
}

@Composable
private fun ReceiverFields(
    shown: ShownReceiverForm,
    typed: @Composable (ShownReceiverField) -> Unit,
    typing: Typing,
    chooseService: (UInt) -> Unit,
    tickEvent: (UInt, Boolean) -> Unit,
    setQuiet: (Boolean) -> Unit,
    choosePicture: (UInt) -> Unit,
) {
    Text(shown.title, style = MaterialTheme.typography.titleSmall)
    shown.services?.let { services ->
        Choice(
            shown.serviceLabel,
            services,
            shown.service.toInt(),
            {
                chooseService(it.toUInt())
                typing.changed()
            },
            style = Words.bodyMedium,
        )
    }
    shown.fields.forEach { typed(it) }
    Text(shown.eventsLabel)
    shown.events.forEachIndexed { index, event ->
        SwitchRow(event.label, event.isOn) {
            tickEvent(index.toUInt(), it)
            typing.changed()
        }
    }
    shown.shares?.let { typed(it) }
    SwitchRow(shown.quietLabel, shown.isQuiet) {
        setQuiet(it)
        typing.changed()
    }

    if (shown.isQuiet) {
        shown.quietFields.forEach { typed(it) }
        shown.quietHelp?.let { Quiet(it) }
    }

    Choice(
        shown.pictureLabel,
        shown.pictures,
        shown.picture.toInt(),
        {
            choosePicture(it.toUInt())
            typing.changed()
        },
        style = Words.bodyMedium,
    )
    Quiet(shown.pictureHelp)
    typed(shown.opens)
}

private fun keyboardFor(slot: PrinterReceiverText) =
    when (slot) {
        PrinterReceiverText.ADDRESS,
        PrinterReceiverText.OPENS -> KeyboardType.Uri
        else -> KeyboardType.Text
    }
