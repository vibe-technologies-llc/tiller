import SwiftUI
import TillerMobile
import TillerPhone

struct TimelapsePage: View {
    let line: Line

    @SceneStorage private var playing: String?

    init(line: Line) {
        self.line = line
        _playing = SceneStorage("timelapse.playing.\(line.saved.id)")
    }

    var body: some View {
        let timelapse = line.showing.timelapse
        let film = timelapse.films.first { $0.path == playing }

        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if let blank = timelapse.blank {
                    Empty(glyph: .timelapse, title: blank.title, words: blank.words) {
                        if blank.canTryAgain {
                            PressButton(label: "Try again", onPress: line.readTheTimelapse)
                        }
                    }
                } else {
                    if let told = timelapse.toSetUp {
                        Panel(title: told.title) { Quiet(told.words) }
                    }

                    if let head = timelapse.head {
                        HeadPanel(head: head, line: line)
                    }

                    if let switching = timelapse.switch {
                        Panel(title: "How it is made") {
                            SettingLine(setting: switching, presses: line.presses)

                            ForEach(timelapse.settings, id: \.setting) {
                                SettingLine(setting: $0, presses: line.presses)
                            }
                        }
                    }

                    FilmsPanel(timelapse: timelapse, line: line) { playing = $0 }
                }
            }
            .padding(16)
        }
        .onAppear(perform: line.readTheTimelapse)
        .sheetBelowTheHeader(film?.name ?? "", isShown: film != nil, onDismiss: { playing = nil }) {
            if let film {
                FilmPlayer(film: film, line: line)
                PressButton(label: "Close", fillsItsRoom: true) { playing = nil }
            }
        }
    }
}
