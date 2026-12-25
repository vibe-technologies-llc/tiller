import SwiftUI
import TillerMobile
import TillerPhone

struct SpoolCard: View {
    let line: Line

    @SceneStorage private var isChoosing: Bool
    @Environment(\.paint) private var paint

    init(line: Line) {
        self.line = line
        _isChoosing = SceneStorage(wrappedValue: false, "spool.isChoosing.\(line.saved.id)")
    }

    var body: some View {
        if let card = line.showing.spool {
            let choices = isChoosing ? line.showing.spoolChoices : nil

            Panel(title: card.title, isOld: line.showing.standing.isOld) {
                Face(card: card, line: line)
                PressButton(label: card.changeLabel, spoken: card.changeSpoken, refused: card.changeRefused) {
                    line.ask { $0.openTheSpoolList() }
                    isChoosing = true
                }
            }
            .sheetBelowTheHeader(choices?.title ?? "", isShown: choices != nil, onDismiss: close) {
                if let choices {
                    SpoolSheet(choices: choices, line: line, onDone: close)
                }
            }
        }
    }

    private func close() {
        line.ask { $0.closeTheSpoolList() }
        isChoosing = false
    }
}

private struct Face: View {
    let card: ShownSpoolCard
    let line: Line

    @Environment(\.paint) private var paint

    var body: some View {
        if let away = card.away {
            Quiet(away)
        }

        if let spool = card.spool {
            SpoolName(spool: spool)

            if let left = spool.left {
                Text(left).font(.figures)

                if let share = spool.share {
                    ProgressView(value: share).tint(paint.accent).accessibilityHidden(true)
                }
            }
        }

        if let words = card.words {
            Quiet(words)
        }

        if let unreported = card.unreported {
            Quiet(unreported)
        }

        if card.canTryAgain {
            PressButton(label: card.tryAgainLabel, look: .bare) {
                line.ask { $0.readSpoolsAgain() }
            }
        }
    }
}

private struct SpoolSheet: View {
    let choices: ShownSpoolChoices
    let line: Line
    let onDone: () -> Void

    @SceneStorage private var typed: String

    init(choices: ShownSpoolChoices, line: Line, onDone: @escaping () -> Void) {
        self.choices = choices
        self.line = line
        self.onDone = onDone
        _typed = SceneStorage(wrappedValue: choices.search, "spool.search.\(line.saved.id)")
    }

    var body: some View {
        Field(label: choices.searchLabel, text: $typed)
            .onChange(of: typed) { _, text in
                line.ask { $0.searchSpools(text: text) }
            }
            .onAppear {
                let text = typed

                line.ask { $0.searchSpools(text: text) }
            }

        if let refused = choices.refused {
            Quiet(refused)
        }

        VStack(spacing: 8) {
            ForEach(Array(choices.rows.enumerated()), id: \.offset) { _, row in
                SpoolRow(row: row) {
                    onDone()

                    if row.chosenLabel == nil {
                        line.presses.press(row.button.action)
                    }
                }
            }
        }

        if let words = choices.words {
            Quiet(words)
        }

        if choices.canTryAgain {
            PressButton(label: choices.tryAgainLabel, look: .bare) {
                line.ask { $0.readSpoolsAgain() }
            }
        }
    }
}

private struct SpoolRow: View {
    let row: ShownSpoolChoice
    let onChoose: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        Button(action: onChoose) {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    if let spool = row.spool {
                        SpoolName(spool: spool, left: spool.left)
                    }

                    if let none = row.noneLabel {
                        Text(none)
                    }
                }

                Spacer(minLength: 0)

                if let chosen = row.chosenLabel {
                    Text(chosen).font(.label).foregroundStyle(paint.accent)
                }
            }
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityValue(row.chosenLabel == nil ? row.button.refused ?? "" : "")
    }
}

private struct SpoolName: View {
    let spool: ShownSpool
    var left: String?

    var body: some View {
        HStack(spacing: 12) {
            Swatch(colours: spool.colours)

            VStack(alignment: .leading, spacing: 2) {
                Text(spool.title)
                Quiet(spool.about)

                if let left {
                    Quiet(left)
                }
            }
        }
    }
}

private struct Swatch: View {
    let colours: [String]

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        HStack(spacing: 0) {
            ForEach(Array(colours.enumerated()), id: \.offset) { _, colour in
                Color(css: colour)
            }
        }
        .frame(width: 24, height: 24)
        .clipShape(shape)
        .overlay { shape.strokeBorder(paint.border) }
        .accessibilityHidden(true)
    }
}
