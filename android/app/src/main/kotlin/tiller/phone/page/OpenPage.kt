package tiller.phone.page

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.page.settings.SettingsPage
import tiller.phone.part.Empty
import tiller.phone.part.PressButton
import tiller.phone.printer.Line
import tiller.phone.shell.PageHere
import uniffi.tiller_mobile.ShownAddress

@Composable
fun OpenPage(page: PageHere, line: Line, desk: Desk, isWide: Boolean) {
    if (line.showing.signIn.isAsked) {
        AskedForAKey(line)
        return
    }

    when (page) {
        PageHere.DASHBOARD -> DashboardPage(line, isWide)
        PageHere.FILES -> FilesPage(line)
        PageHere.CONSOLE -> ConsolePage(line)
        PageHere.CAMERAS -> CamerasPage(line)
        PageHere.QUEUE -> QueuePage(line)
        PageHere.HISTORY -> HistoryPage(line)
        PageHere.MACHINE -> MachinePage(line)
        PageHere.BED_MESH -> MeshPage(line)
        PageHere.VIEWER -> ViewerPage(line)
        PageHere.TIMELAPSE -> TimelapsePage(line)
        PageHere.SETTINGS -> SettingsPage(line, desk)
    }
}

@Composable
private fun AskedForAKey(line: Line) {
    val signIn = line.showing.signIn
    val browser = LocalUriHandler.current
    val website = line.printer.urlOf(ShownAddress("/", isAtThePrinter = true))

    Empty(
        R.drawable.icon_key,
        signIn.headline,
        "${signIn.words} ${stringResource(R.string.sign_in_not_here)}",
        Modifier.fillMaxSize(),
    ) {
        PressButton(stringResource(R.string.open_in_the_browser), { browser.openUri(website) })
    }
}
