import SwiftUI
import TillerMobile
import TillerPhone

struct MoveSheet: View {
    let items: [String]
    let line: Line
    let onDone: () -> Void

    @State private var place: String

    init(items: [String], from: String, line: Line, onDone: @escaping () -> Void) {
        self.items = items
        self.line = line
        self.onDone = onDone
        _place = State(initialValue: from)
    }

    var body: some View {
        let _ = (line.showing.files, line.showing.standing, line.showing.job)

        if let choice = try? line.printer.folderChoice(folder: place, items: items) {
            Quiet(choice.title)

            if let above = choice.above {
                PressButton(label: "↑ \(above.name)", look: .bare, spoken: above.name, fillsItsRoom: true) {
                    place = above.path
                }
            }

            ForEach(choice.folders, id: \.path) { folder in
                PressButton(label: folder.name, fillsItsRoom: true) { place = folder.path }
            }

            if !choice.words.isEmpty {
                Quiet(choice.words)
            }

            PressButton(
                label: choice.go.label,
                look: .primary,
                refused: choice.go.refused,
                fillsItsRoom: true
            ) {
                line.presses.press(choice.go.action)

                if choice.go.refused == nil {
                    onDone()
                }
            }

            if let refused = choice.go.refused {
                Quiet(refused)
            }
        }

        PressButton(label: "Cancel", fillsItsRoom: true, onPress: onDone)
            .onChange(of: place, initial: true) {
                line.ask { [place] in try? $0.lookIntoFolder(folder: place, isAllBelow: false) }
            }
    }
}
