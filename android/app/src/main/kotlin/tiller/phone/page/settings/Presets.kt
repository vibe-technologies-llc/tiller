package tiller.phone.page.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.KeyboardType
import tiller.phone.part.ActionButton
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterPresetText

private const val NEW = ""

@Composable
fun PresetsSection(line: Line) {
    var editing by rememberSaveable { mutableStateOf<String?>(null) }

    editing?.let { id ->
        PresetEditor(line, id) {
            line.forms.drop(presetKey(id))
            editing = null
        }
        return
    }

    val settings = line.showing.settings

    settings.refused?.let { Quiet(it) }
    settings.noPresetWords?.let { Quiet(it) }
    settings.presets.forEach { preset ->
        Column {
            Text(preset.name)
            Text(preset.words, color = LocalPaint.current.muted, style = Figures)
            Deeds {
                OpenDeed(preset.changeLabel, preset.name) { editing = preset.id }
                NamedDeed(preset.delete, preset.name, line)
            }
        }
        HorizontalDivider(color = LocalPaint.current.border)
    }
    PressButton(
        settings.newPreset.label,
        { editing = NEW },
        look = Look.PRIMARY,
        refused = settings.newPreset.refused,
    )

    val offered = settings.offered

    if (offered.rows.isNotEmpty()) {
        Panel(offered.title) {
            offered.rows.forEach { row ->
                Column {
                    Text("${row.name}, ${row.from}")
                    Text(row.words, color = LocalPaint.current.muted, style = Figures)
                    row.note?.let { Quiet(it) }
                    NamedDeed(row.take, "${row.name} ${row.from}", line, Look.PLAIN)
                }
            }
            offered.takeAll?.let { ActionButton(it, line.presses) }
        }
    }
}

private fun presetKey(id: String) = "preset:$id"

@Composable
private fun PresetEditor(line: Line, id: String, onClose: () -> Unit) {
    val form =
        line.forms.held(presetKey(id)) {
            if (id == NEW) line.printer.newPreset() else line.printer.changePreset(id)
        }

    if (form == null) {
        ClosedOnceKept(true, onClose)
        return
    }

    val typing = rememberTyping()
    val shown = shownAs(line, typing) { form.shown() }

    GivenUpByGoingBack(onClose)
    ClosedOnceKept(shown.isKept, onClose)

    Text(shown.title, style = MaterialTheme.typography.titleSmall)
    Quiet(shown.about)
    TypedField(
        shown.nameLabel,
        typing,
        { form.text(PrinterPresetText.Name) },
        { form.typeText(PrinterPresetText.Name, it) },
        example = shown.nameExample,
    )
    shown.heaters.forEach { heater ->
        TypedField(
            heater.label,
            typing,
            { form.text(heater.slot) },
            { form.typeText(heater.slot, it) },
            example = heater.example,
            problem = heater.problem,
            keyboard = KeyboardType.Decimal,
        )
    }
    FormButtons(shown.backLabel, shown.saveLabel, shown.refused, shown.isWaiting, onClose) {
        save(line, typing, form::save)
    }
}
