package tiller.phone.page.timelapse

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import tiller.phone.R
import tiller.phone.film.FilmTrouble
import tiller.phone.film.Reel
import tiller.phone.film.fetchFilm
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.shell.Sheet
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownFilm

private const val BYTES_IN_A_MEGABYTE = 1024 * 1024

@Composable
fun FilmSheet(film: ShownFilm, line: Line, onDone: () -> Unit) {
    val load = { line.films.load(film.fetch) { file, goesOn -> fetchFilm(line.pictures, film.fetch, file, goesOn) } }

    LaunchedEffect(film.fetch) { load() }

    Sheet(film.name, onDone) {
        when (val reel = line.films.reel) {
            null -> Unit
            is Reel.Fetching -> Fetching(reel.share)
            is Reel.Ready -> FilmPlayer(reel.file)

            is Reel.Failed -> {
                Quiet(wordsFor(reel.trouble))
                PressButton(stringResource(R.string.try_again), { load() }, Modifier.fillMaxWidth())
            }
        }

        PressButton(stringResource(R.string.close), onDone, Modifier.fillMaxWidth())
    }
}

@Composable
private fun Fetching(share: Float?) {
    val paint = LocalPaint.current
    val words = stringResource(R.string.fetching_the_video)
    val described = Modifier.fillMaxWidth().semantics { contentDescription = words }

    Quiet(words)

    if (share == null) {
        LinearProgressIndicator(described, color = paint.accent, trackColor = paint.border)
    } else {
        LinearProgressIndicator(progress = { share }, described, color = paint.accent, trackColor = paint.border)
    }
}

@Composable
private fun wordsFor(trouble: FilmTrouble): String =
    when (trouble) {
        is FilmTrouble.NotReached,
        is FilmTrouble.Unwanted -> stringResource(R.string.video_not_reached)

        is FilmTrouble.NotGiven -> stringResource(R.string.video_not_given, trouble.status)
        is FilmTrouble.TooLarge -> stringResource(R.string.video_too_large, trouble.most / BYTES_IN_A_MEGABYTE)
        is FilmTrouble.NoRoom -> stringResource(R.string.video_no_room)
    }
