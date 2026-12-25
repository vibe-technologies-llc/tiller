package tiller.phone.page.timelapse

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PictureOfPrint
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownFilm
import uniffi.tiller_mobile.ShownTimelapse

@Composable
fun FilmsPanel(timelapse: ShownTimelapse, line: Line, onTryAgain: () -> Unit, onPlay: (String) -> Unit) {
    Panel(stringResource(R.string.videos)) {
        timelapse.filmsBlank?.let { blank ->
            Text(blank.title)
            Quiet(blank.words)

            if (blank.canTryAgain) {
                PressButton(stringResource(R.string.try_again), onTryAgain)
            }
        }

        timelapse.films.forEachIndexed { index, film ->
            if (index > 0) {
                HorizontalDivider(color = LocalPaint.current.border)
            }

            Film(film, line, onPlay)
        }

        if (timelapse.moreFilms > 0u) {
            PressButton(
                stringResource(R.string.show_more),
                {
                    val wanted = line.showing.showMoreFilms()

                    line.ask { line.printer.readTimelapse(wanted) }
                },
                Modifier.fillMaxWidth(),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Film(film: ShownFilm, line: Line, onPlay: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            Modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = film.spoken },
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            PictureOfPrint(film.picture, line.pictures, 72.dp)
            Column(Modifier.weight(1f)) {
                Text(film.name, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Quiet(film.facts)
            }
        }

        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (film.isAVideo) {
                PressButton(
                    stringResource(R.string.play),
                    { onPlay(film.path) },
                    spoken = stringResource(R.string.play_film, film.name),
                )
            }

            ActionButton(film.delete, line.presses, look = Look.DANGER, spoken = "${film.delete.label} ${film.name}")
        }

        film.delete.refused?.let { Quiet(it) }
    }
}
