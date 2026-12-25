package tiller.phone.page

import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.film.stillShown
import tiller.phone.page.timelapse.FilmSheet
import tiller.phone.page.timelapse.FilmsPanel
import tiller.phone.page.timelapse.HeadPanel
import tiller.phone.page.timelapse.SettingRow
import tiller.phone.part.Empty
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import uniffi.tiller_mobile.ShownFilm

@Composable
fun TimelapsePage(line: Line) {
    val timelapse = line.showing.timelapse
    var playing by rememberSaveable { mutableStateOf<String?>(null) }
    var lastShown by remember { mutableStateOf<ShownFilm?>(null) }
    val film = stillShown(timelapse.films, lastShown) { it.path == playing }
    val activity = LocalActivity.current

    SideEffect { lastShown = film }
    LaunchedEffect(line) { read(line) }
    LaunchedEffect(playing != null && film == null && timelapse.films.isNotEmpty()) {
        if (playing != null && film == null && timelapse.films.isNotEmpty()) {
            playing = null
            line.films.drop()
        }
    }
    DisposableEffect(line) {
        onDispose {
            if (activity?.isChangingConfigurations != true) {
                line.films.drop()
            }
        }
    }

    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val blank = timelapse.blank

        if (blank != null) {
            item(key = "blank") {
                Empty(R.drawable.icon_timelapse, blank.title, blank.words) {
                    if (blank.canTryAgain) {
                        PressButton(stringResource(R.string.try_again), { read(line) })
                    }
                }
            }
            return@LazyColumn
        }

        timelapse.toSetUp?.let { told -> item(key = "set up") { Panel(told.title) { Quiet(told.words) } } }
        timelapse.head?.let { head -> item(key = "head") { HeadPanel(head, timelapse.switch, line) } }

        if (timelapse.settings.isNotEmpty()) {
            item(key = "settings") {
                Panel(stringResource(R.string.how_it_is_made)) {
                    timelapse.settings.forEach { SettingRow(it, line.presses) }
                }
            }
        }

        item(key = "films") {
            FilmsPanel(timelapse, line, { read(line) }) { playing = it }
        }
    }

    film?.let {
        FilmSheet(it, line) {
            playing = null
            line.films.drop()
        }
    }
}

private fun read(line: Line) {
    val wanted = line.showing.filmsWanted

    line.ask { line.printer.readTimelapse(wanted) }
}
