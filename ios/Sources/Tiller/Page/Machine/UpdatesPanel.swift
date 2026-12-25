import SwiftUI
import TillerMobile
import TillerPhone

struct UpdatesPanel: View {
    let updates: ShownUpdates
    let line: Line
    let onOpen: (String) -> Void

    var body: some View {
        if updates.blank != nil || updates.head != nil || updates.run != nil || !updates.rows.isEmpty {
            Panel(title: "Updates") {
                if let run = updates.run {
                    StepsOfARun(run: run)
                }

                if let blank = updates.blank {
                    Text(blank.title)
                    Quiet(blank.words)

                    if blank.canTryAgain {
                        PressButton(label: "Try again") { line.ask { $0.readUpdatesAgain() } }
                    }
                } else {
                    if let head = updates.head {
                        StateWords(words: head.headline, tone: head.tone)
                        Quiet(head.words)
                        Deeds(buttons: head.buttons, presses: line.presses)
                    }

                    ForEach(updates.rows, id: \.name) { program in
                        OpenRow {
                            onOpen(program.name)
                        } content: {
                            Text(program.title)
                            Text(program.versions).font(.smallFigures)
                            StateWords(words: program.headline, tone: program.tone)
                        }
                    }
                }
            }
        }
    }
}

private struct StepsOfARun: View {
    let run: ShownUpdateRun

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                if run.isUnderWay {
                    ProgressView()
                }

                StateWords(words: run.headline, tone: run.tone)
            }

            Quiet(run.words)

            if let earlier = run.earlier {
                Quiet(earlier)
            }

            ForEach(run.lines.indices, id: \.self) { index in
                Text(run.lines[index]).font(.smallFigures)
            }

            Rule()
        }
    }
}
