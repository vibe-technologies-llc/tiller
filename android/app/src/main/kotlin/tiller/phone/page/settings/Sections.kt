package tiller.phone.page.settings

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.page.card.SpoolCard
import tiller.phone.printer.Line
import uniffi.tiller_mobile.PrinterSpan

enum class Section {
    THEMES,
    ARRANGING,
    CHECKS,
    NOTICES,
    PRESETS,
    UNITS,
    SPOOL,
    PRICES,
    USERS,
}

fun offeredSections(line: Line): List<Section> = offeredSections(
        line.showing.receivers != null,
        line.showing.spool != null,
        line.showing.users != null,
    )

fun offeredSections(hasNotices: Boolean, hasSpools: Boolean, hasUsers: Boolean): List<Section> =
    Section.entries.filter {
        when (it) {
            Section.NOTICES -> hasNotices
            Section.SPOOL -> hasSpools
            Section.USERS -> hasUsers
            else -> true
        }
    }

@Composable
fun sectionTitle(section: Section, line: Line, desk: Desk): String {
    val isDarkAround = isSystemInDarkTheme()

    return when (section) {
        Section.THEMES -> desk.look.themes(line.printer, isDarkAround).title
        Section.ARRANGING -> line.showing.arranging.title
        Section.CHECKS -> stringResource(R.string.settings_checks)
        Section.NOTICES -> line.showing.receivers?.title.orEmpty()
        Section.PRESETS -> stringResource(R.string.settings_presets)
        Section.UNITS -> stringResource(R.string.settings_units)
        Section.SPOOL -> line.showing.spool?.title.orEmpty()
        Section.PRICES -> pricesTitle(line)
        Section.USERS -> line.showing.users?.title.orEmpty()
    }
}

@Composable
private fun pricesTitle(line: Line): String =
    remember(line, line.showing.historyRead) {
        line.printer.statistics(PrinterSpan.ALL, 1.0, 1.0).prices.label
    }

@Composable
fun SectionBody(section: Section, line: Line, desk: Desk, onDone: () -> Unit) {
    when (section) {
        Section.THEMES -> ThemesSection(line, desk)
        Section.ARRANGING -> ArrangingSection(line)
        Section.CHECKS -> ChecksSection(line)
        Section.NOTICES -> NoticesSection(line)
        Section.PRESETS -> PresetsSection(line)
        Section.UNITS -> UnitsSection(line)
        Section.SPOOL -> SpoolCard(line)
        Section.PRICES -> PricesSection(line, onDone)
        Section.USERS -> UsersSection(line)
    }
}
