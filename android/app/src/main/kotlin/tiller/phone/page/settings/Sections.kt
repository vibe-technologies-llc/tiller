package tiller.phone.page.settings

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.printer.Line

enum class Section {
    THEMES,
    CHECKS,
    NOTICES,
    PRESETS,
    UNITS,
}

fun offeredSections(line: Line): List<Section> = offeredSections(line.showing.receivers != null)

fun offeredSections(hasNotices: Boolean): List<Section> =
    Section.entries.filter { it != Section.NOTICES || hasNotices }

@Composable
fun sectionTitle(section: Section, line: Line, desk: Desk): String {
    val isDarkAround = isSystemInDarkTheme()

    return when (section) {
        Section.THEMES -> desk.look.themes(line.printer, isDarkAround).title
        Section.CHECKS -> stringResource(R.string.settings_checks)
        Section.NOTICES -> line.showing.receivers?.title.orEmpty()
        Section.PRESETS -> stringResource(R.string.settings_presets)
        Section.UNITS -> stringResource(R.string.settings_units)
    }
}

@Composable
fun SectionBody(section: Section, line: Line, desk: Desk, onDone: () -> Unit) {
    when (section) {
        Section.THEMES -> ThemesSection(line, desk)
        Section.CHECKS -> ChecksSection(line)
        Section.NOTICES -> NoticesSection(line)
        Section.PRESETS -> PresetsSection(line)
        Section.UNITS -> UnitsSection(line)
    }
}
