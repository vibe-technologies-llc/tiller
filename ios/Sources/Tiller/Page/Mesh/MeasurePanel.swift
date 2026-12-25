import SwiftUI
import TillerMobile
import TillerPhone

struct MeasurePanel: View {
    let mesh: ShownMesh
    let line: Line

    @SceneStorage private var name: String

    init(mesh: ShownMesh, line: Line) {
        self.mesh = mesh
        self.line = line
        _name = SceneStorage(wrappedValue: "", "mesh.keepAs.\(line.saved.id)")
    }

    var body: some View {
        Panel(title: "Measure") {
            if let progress = mesh.progress {
                Quiet(progress.words)

                if let share = progress.share {
                    ProgressView(value: min(max(share, 0), 1)).accessibilityLabel(progress.words)
                }
            }

            Field(label: "Keep as", text: $name, example: "default")

            ForEach(mesh.measure, id: \.name) { way in
                PressButton(
                    label: mesh.measure.count > 1 ? way.name : way.button.label,
                    look: .primary,
                    spoken: way.button.label,
                    refused: way.button.refused,
                    fillsItsRoom: true
                ) {
                    line.presses.press(action(of: way))
                }
            }

            ForEach(reasons, id: \.self) { Quiet($0) }
        }
    }

    private var reasons: [String] {
        Set(mesh.measure.compactMap(\.button.refused)).sorted()
    }

    private func action(of way: ShownMeasure) -> PrinterAction {
        if case .mesh(.measure(_, let probe)) = way.button.action, !name.isEmpty {
            .mesh(deed: .measure(profile: name, way: probe))
        } else {
            way.button.action
        }
    }
}
