package tiller.phone.page.settings

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import tiller.phone.Desk
import tiller.phone.printer.Line

enum class Section {
    THEMES
}

fun offeredSections(line: Line): List<Section> = Section.entries

@Composable
fun sectionTitle(section: Section, line: Line, desk: Desk): String {
    val isDarkAround = isSystemInDarkTheme()

    return when (section) {
        Section.THEMES -> desk.look.themes(line.printer, isDarkAround).title
    }
}

@Composable
fun SectionBody(section: Section, line: Line, desk: Desk, onDone: () -> Unit) {
    when (section) {
        Section.THEMES -> ThemesSection(line, desk)
    }
}
