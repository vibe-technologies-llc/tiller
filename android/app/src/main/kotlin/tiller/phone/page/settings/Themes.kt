package tiller.phone.page.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.graphics.toColorInt
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.part.Choice
import tiller.phone.part.Glyph
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import tiller.phone.theme.Words
import uniffi.tiller_mobile.PrinterThemeText
import uniffi.tiller_mobile.ShownDeviceTheme
import uniffi.tiller_mobile.ShownTheme
import uniffi.tiller_mobile.ShownThemeColour
import uniffi.tiller_mobile.ShownThemeForm
import uniffi.tiller_mobile.ShownToken

private val SWATCH_TOKENS = listOf("ground", "panel", "accent", "text")

@Composable
fun LookChoice(desk: Desk) {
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

@Composable
fun ThemeChoices(line: Line, desk: Desk, deeds: @Composable (ShownDeviceTheme) -> Unit = {}) {
    val isDarkAround = isSystemInDarkTheme()
    val themes =
        remember(line, desk.lookChanged, line.showing.settingsRead, isDarkAround) {
            desk.look.themes(line.printer, isDarkAround)
        }

    Quiet(themes.words)
    themes.refused?.let { Quiet(it) }
    themes.rows.forEach { theme ->
        Column {
            ThemeRow(theme) { desk.pickATheme(line, theme.id) }
            deeds(theme)
        }
        HorizontalDivider(color = LocalPaint.current.border)
    }
}

@Composable
private fun ThemeRow(theme: ShownDeviceTheme, onPick: () -> Unit) {
    val paint = LocalPaint.current

    Row(
        Modifier.fillMaxWidth()
            .heightIn(min = 48.dp)
            .selectable(theme.isPicked, role = Role.RadioButton, onClick = onPick)
            .semantics { contentDescription = theme.spoken },
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Swatches(SWATCH_TOKENS.mapNotNull { name -> theme.tokens.colourOf(name) })
        Column(Modifier.weight(1f)) {
            Text(theme.name)
            Quiet(theme.words)
        }

        if (theme.isPicked) {
            Glyph(R.drawable.icon_check, tint = paint.accent)
        }
    }
}

fun List<ShownToken>.colourOf(name: String): String? = find { it.name == name }?.colour

private fun colour(written: String) = Color(written.toColorInt())

@Composable
private fun Swatches(colours: List<String>) {
    val shape = MaterialTheme.shapes.small

    Row(Modifier.size(width = 40.dp, height = 24.dp).clip(shape).border(1.dp, LocalPaint.current.border, shape)) {
        colours.forEach { Box(Modifier.weight(1f).fillMaxHeight().background(colour(it))) }
    }
}

@Composable
fun ThemesSection(line: Line, desk: Desk) {
    var editing by rememberSaveable { mutableStateOf<String?>(null) }

    editing?.let { key ->
        ThemeEditor(line, key) {
            line.forms.drop(key)
            editing = null
        }
        return
    }

    val settings = line.showing.settings
    val kept = settings.themes.associateBy(ShownTheme::id)

    LookChoice(desk)
    ThemeChoices(line, desk) { theme ->
        kept[theme.id]?.let { known -> ThemeDeeds(line, known, theme.name) { editing = it } }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ThemeDeeds(line: Line, theme: ShownTheme, name: String, onEdit: (String) -> Unit) {
    val refused = line.showing.settings.refused

    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        PressButton(
            theme.copyLabel,
            { onEdit("$COPY${theme.id}") },
            look = Look.BARE,
            spoken = "${theme.copyLabel} $name",
            refused = refused,
        )
        theme.changeLabel?.let { label ->
            PressButton(label, { onEdit("$CHANGE${theme.id}") }, look = Look.BARE, spoken = "$label $name")
        }
        theme.delete?.let { delete ->
            PressButton(
                delete.label,
                { line.presses.press(delete.action) },
                look = Look.BARE,
                spoken = "${delete.label} $name",
                refused = delete.refused,
            )
        }
    }
}

private const val COPY = "copy:"
private const val CHANGE = "change:"

@Composable
private fun ThemeEditor(line: Line, key: String, onClose: () -> Unit) {
    val form =
        line.forms.held(key) {
            if (key.startsWith(COPY)) {
                line.printer.copyTheme(key.removePrefix(COPY))
            } else {
                line.printer.changeTheme(key.removePrefix(CHANGE))
            }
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
        { form.text(PrinterThemeText.Name) },
        { form.typeText(PrinterThemeText.Name, it) },
    )
    Choice(
        shown.schemeLabel,
        shown.schemes,
        shown.scheme.toInt(),
        {
            form.chooseScheme(it.toUInt())
            typing.changed()
        },
        style = Words.bodyMedium,
    )
    Sample(shown)
    shown.faint?.let { Quiet(it) }
    shown.groups.forEach { group ->
        Panel(group.title) {
            group.colours.forEach { row ->
                ColourField(row, typing, { form.text(row.slot) }) { form.typeText(row.slot, it) }
            }
        }
    }
    FormButtons(
        shown.backLabel,
        shown.saveLabel,
        shown.refused,
        shown.isWaiting,
        onClose,
    ) {
        save(line, typing, form::save)
    }
}

@Composable
private fun ColourField(row: ShownThemeColour, typing: Typing, held: () -> String, type: (String) -> Unit) {
    val shape = MaterialTheme.shapes.small
    val paint = LocalPaint.current

    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(width = 32.dp, height = 48.dp).background(colour(row.colour), shape).border(1.dp, paint.border, shape))
        TypedField(row.label, typing, held, type, Modifier.weight(1f), problem = row.problem)
    }
}

@Composable
private fun Sample(shown: ShownThemeForm) {
    val tokens = shown.preview
    val ground = tokens.colourOf("ground") ?: return
    val panel = tokens.colourOf("panel") ?: return
    val text = tokens.colourOf("text") ?: return
    val accent = tokens.colourOf("accent") ?: return
    val danger = tokens.colourOf("danger") ?: return

    Row(
        Modifier.fillMaxWidth().background(colour(ground), MaterialTheme.shapes.medium).heightIn(min = 64.dp),
        Arrangement.SpaceEvenly,
        Alignment.CenterVertically,
    ) {
        listOf(text, accent, danger).forEach { ink ->
            Box(Modifier.background(colour(panel), MaterialTheme.shapes.small).size(width = 64.dp, height = 40.dp), Alignment.Center) {
                Box(Modifier.size(width = 32.dp, height = 8.dp).background(colour(ink)))
            }
        }
    }
}
