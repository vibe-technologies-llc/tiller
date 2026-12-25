import SwiftUI
import TillerMobile
import TillerPhone

struct FilmsPanel: View {
    let timelapse: ShownTimelapse
    let line: Line
    let onPlay: (String) -> Void

    var body: some View {
        Panel(title: "Videos") {
            if let blank = timelapse.filmsBlank {
                Text(blank.title)
                Quiet(blank.words)

                if blank.canTryAgain {
                    PressButton(label: "Try again", onPress: line.readTheTimelapse)
                }
            }

            ForEach(timelapse.films, id: \.path) { film in
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 12) {
                        PictureOfPrint(path: film.picture, source: line.pictures, side: 72)

                        VStack(alignment: .leading, spacing: 2) {
                            Text(film.name).lineLimit(2)
                            Quiet(film.facts)
                        }
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(film.spoken)

                    Beside {
                        if film.isAVideo {
                            PressButton(label: "Play", spoken: "Play \(film.name)", fillsItsRoom: true) {
                                onPlay(film.path)
                            }
                        }

                        ActionButton(
                            button: film.delete,
                            presses: line.presses,
                            look: .danger,
                            spoken: "\(film.delete.label) \(film.name)",
                            fillsItsRoom: true
                        )
                    }
                }
            }

            if timelapse.moreFilms > 0 {
                PressButton(label: "Show more", fillsItsRoom: true, onPress: line.showMoreFilms)
            }
        }
    }
}
