import SwiftUI
import TillerMobile
import TillerPhone

struct QueuePage: View {
    let line: Line

    @SceneStorage private var open: String?

    init(line: Line) {
        self.line = line
        _open = SceneStorage("queue.open.\(line.saved.id)")
    }

    var body: some View {
        let queue = line.showing.queue
        let row = queue.rows.first { $0.id == open }

        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let head = queue.head {
                    Head(head: head, presses: line.presses)
                    Rule()
                }

                if let blank = queue.blank {
                    Empty(glyph: .queue, title: blank.title, words: blank.words) {
                        if blank.canTryAgain {
                            PressButton(label: "Try again") { line.ask { $0.readQueueAgain() } }
                        }
                    }
                }

                LazyVStack(spacing: 0) {
                    ForEach(queue.rows, id: \.id) { row in
                        QueuedRow(row: row, pictures: line.pictures) { open = row.id }
                        Rule()
                    }

                    Color.clear
                        .frame(height: 1)
                        .id(queue.rows.count)
                        .onAppear(perform: line.showing.showMoreQueued)
                        .accessibilityHidden(true)
                }
            }
        }
        .onAppear { line.ask { $0.readQueue() } }
        .sheetBelowTheHeader(row?.name ?? "", isShown: row != nil, onDismiss: { open = nil }) {
            if let row {
                QueuedSheet(row: row, line: line)
            }
        }
    }
}

private struct Head: View {
    let head: ShownQueueHead
    let presses: Presses

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            StateWords(words: head.headline, tone: head.tone)

            if let why = head.why {
                Quiet(why)
            }

            if !head.words.isEmpty {
                Quiet(head.words)
            }

            Facts(facts: head.facts)

            Beside {
                ActionButton(button: head.button, presses: presses, look: .primary, fillsItsRoom: true)
                ActionButton(button: head.clearing, presses: presses, look: .danger, fillsItsRoom: true)
            }
        }
        .padding(16)
    }
}

private struct QueuedRow: View {
    let row: ShownQueued
    let pictures: PictureSource
    let onOpen: () -> Void

    var body: some View {
        Button(action: onOpen) {
            HStack(spacing: 12) {
                Text(row.place).font(.figures)
                PictureOfPrint(path: row.picture, source: pictures, side: 48)

                VStack(alignment: .leading, spacing: 2) {
                    Text(row.name).lineLimit(2)
                    Quiet(row.facts)
                }
                .multilineTextAlignment(.leading)

                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(row.spoken)
    }
}

private struct QueuedSheet: View {
    let row: ShownQueued
    let line: Line

    var body: some View {
        HStack(spacing: 12) {
            PictureOfPrint(path: row.picture, source: line.pictures, side: 72)
            Quiet(row.facts)
        }

        ForEach(row.deeds, id: \.label) { deed in
            let refused = deed.refused ?? deed.button?.refused

            PressButton(label: deed.label, refused: refused, fillsItsRoom: true) {
                if let button = deed.button {
                    line.presses.press(button.action)
                }
            }

            if let refused {
                Quiet(refused)
            }
        }
    }
}
