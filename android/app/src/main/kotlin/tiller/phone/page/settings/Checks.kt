package tiller.phone.page.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.KeyboardType
import tiller.phone.part.Choice
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SwitchRow
import tiller.phone.printer.Line
import tiller.phone.theme.Words

private const val TEST = "test"

@Composable
fun ChecksSection(line: Line) {
    var isMaking by rememberSaveable { mutableStateOf(false) }

    if (isMaking) {
        TestEditor(line) {
            line.forms.drop(TEST)
            isMaking = false
        }
        return
    }

    val settings = line.showing.settings

    settings.refused?.let { Quiet(it) }
    settings.checks.forEach { check ->
        Column {
            SwitchRow(check.title, check.isOn, check.switch.refused == null) { line.presses.press(check.switch.action) }
            Quiet(check.about)
        }
    }
    Panel(settings.ownTests.title) {
        settings.ownTests.noneWords?.let { Quiet(it) }
        settings.ownTests.rows.forEach { test ->
            Column {
                Text(test.title)
                Deeds { NamedDeed(test.delete, test.title, line) }
            }
        }
        PressButton(
            settings.newTest.label,
            { isMaking = true },
            look = Look.PRIMARY,
            refused = settings.newTest.refused,
        )
    }
}

@Composable
private fun TestEditor(line: Line, onClose: () -> Unit) {
    val form = line.forms.held(TEST) { line.printer.newOwnTest() } ?: return
    val typing = rememberTyping()
    val shown = shownAs(line, typing) { form.shown() }

    GivenUpByGoingBack(onClose)
    ClosedOnceKept(shown.isKept, onClose)

    Text(shown.title, style = MaterialTheme.typography.titleSmall)
    Choice(
        shown.kindLabel,
        shown.kinds,
        shown.kind.toInt(),
        {
            form.chooseKind(it.toUInt())
            typing.changed()
        },
        style = Words.bodyMedium,
    )

    val kind = shown.kinds[shown.kind.toInt()]

    TypedField(
        if (shown.unit.isEmpty()) kind else "$kind, ${shown.unit}",
        typing,
        form::text,
        form::typeText,
        example = shown.example,
        keyboard = if (shown.unit.isEmpty()) KeyboardType.Text else KeyboardType.Decimal,
    )
    FormButtons(shown.backLabel, shown.saveLabel, shown.refused, shown.isWaiting, onClose) {
        save(line, typing, form::save)
    }
}
