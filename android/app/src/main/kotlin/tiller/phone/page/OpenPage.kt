package tiller.phone.page

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import tiller.phone.Desk
import tiller.phone.page.settings.SettingsPage
import tiller.phone.printer.Line
import tiller.phone.shell.PageHere

@Composable
fun OpenPage(page: PageHere, line: Line, desk: Desk, isWide: Boolean) {
    if (line.showing.signIn.isAsked) {
        SignInPage(line)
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
        PageHere.LIGHTS -> LightsPage(line)
        PageHere.SETTINGS -> SettingsPage(line, desk)
    }
}
