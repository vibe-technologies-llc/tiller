import SwiftUI
import TillerMobile
import TillerPhone

struct HistoryPage: View {
    let line: Line
    let onView: () -> Void

    @SceneStorage private var open: String?
    @State private var importing: PrinterPrintImport?

    init(line: Line, onView: @escaping () -> Void) {
        self.line = line
        self.onView = onView
        _open = SceneStorage("history.open.\(line.saved.id)")
    }

    var body: some View {
        let history = line.showing.history
        let row = history.rows.first { $0.id == open }
        let details = line.showing.printDetails
        let about = details?.print.flatMap { $0.id == open ? $0 : nil }

        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let label = history.importLabel {
                    PressButton(label: label, fillsItsRoom: true) { importing = line.printer.newPrintImport() }
                        .padding(.horizontal, 16)
                        .padding(.vertical, 8)
                }

                if !history.words.isEmpty {
                    Quiet(history.words).padding(.horizontal, 16).padding(.vertical, 8)
                }

                if let blank = history.blank {
                    Empty(glyph: .history, title: blank.title, words: blank.words) {
                        if blank.canTryAgain {
                            PressButton(label: "Try again") { line.ask { $0.readHistoryAgain() } }
                        }
                    }
                }

                LazyVStack(spacing: 0) {
                    ForEach(history.rows, id: \.id) { past in
                        PastRow(past: past, pictures: line.pictures) { open = past.id }
                        Rule()
                    }

                    Color.clear
                        .frame(height: 1)
                        .id(history.rows.count)
                        .onAppear(perform: line.showMorePrints)
                        .accessibilityHidden(true)
                }
            }
        }
        .onAppear(perform: line.readTheHistory)
        .onChange(of: open, initial: true) {
            line.ask { [open] printer in
                if let open {
                    printer.openPrint(id: open)
                } else {
                    printer.closePrint()
                }
            }
        }
        .sheetBelowTheHeader(importing?.shown().title ?? "", isShown: importing != nil, onDismiss: { importing = nil }) {
            if let importing {
                ImportScreen(line: line, form: importing) { self.importing = nil }
            }
        }
        .sheetBelowTheHeader(row?.name ?? about?.name ?? "Print", isShown: open != nil, onDismiss: { open = nil }) {
            if let about {
                AboutSheet(about: about, line: line, onView: onView) { open = nil }
            } else if let blank = details?.blank {
                Text(blank.title).font(.heading)
                Quiet(blank.words)

                if blank.canTryAgain {
                    PressButton(label: "Try again") { line.ask { $0.readHistoryAgain() } }
                }
            }
        }
    }
}

private struct PastRow: View {
    let past: ShownPastPrint
    let pictures: PictureSource
    let onOpen: () -> Void

    var body: some View {
        Button(action: onOpen) {
            HStack(spacing: 12) {
                PictureOfPrint(path: past.picture, source: pictures, side: 48)

                VStack(alignment: .leading, spacing: 2) {
                    Text(past.name).lineLimit(2)
                    StateWords(words: past.outcome, tone: past.tone)
                    Quiet(facts)
                }
                .multilineTextAlignment(.leading)

                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(past.spoken)
    }

    private var facts: String {
        [past.when, past.howLong, past.length, past.weight].filter { !$0.isEmpty }.joined(separator: " · ")
    }
}

private struct AboutSheet: View {
    let about: ShownAboutPrint
    let line: Line
    let onView: () -> Void
    let onDone: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            PictureOfPrint(path: about.picture, source: line.pictures, side: 72)

            VStack(alignment: .leading, spacing: 4) {
                StateWords(words: about.headline, tone: about.tone)

                if !about.why.isEmpty {
                    Quiet(about.why)
                }
            }
        }

        ForEach(about.sections, id: \.title) { section in
            Text(section.title).font(.heading).accessibilityAddTraits(.isHeader)
            Facts(facts: section.facts)
        }

        if let again = about.again {
            press(again, label: "Print again", look: .primary)
        }

        if let notAgain = about.notAgain {
            Quiet(notAgain)
        }

        if let path = about.viewing {
            PressButton(label: about.viewLabel, fillsItsRoom: true) {
                line.viewing.view(path)
                onDone()
                onView()
            }
        }

        if let delete = about.delete {
            press(delete, label: delete.label, look: .danger)
        }
    }

    @ViewBuilder
    private func press(_ button: ShownButton, label: String, look: ButtonLook) -> some View {
        PressButton(label: label, look: look, refused: button.refused, fillsItsRoom: true) {
            line.presses.press(button.action)
            onDone()
        }

        if let refused = button.refused {
            Quiet(refused)
        }
    }
}
