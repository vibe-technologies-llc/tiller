import SwiftUI
import TillerMobile
import TillerPhone

struct MeshPage: View {
    let line: Line

    var body: some View {
        let mesh = line.showing.mesh

        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if let byHand = line.showing.byHand {
                    ByHandPanel(byHand: byHand, presses: line.presses)
                }

                if let blank = mesh.blank {
                    Empty(glyph: .bedMesh, title: blank.title, words: blank.words)
                }

                if !mesh.rows.isEmpty {
                    Panel(title: mesh.name ?? "Bed", isOld: mesh.isOld) {
                        HeatMap(mesh: mesh) { row, column in
                            line.printer.bedMeshReading(row: row, column: column)
                        }
                        HeightsLegend(scale: mesh.scale)
                    }
                }

                if let flatness = mesh.flatness {
                    FlatnessPanel(flatness: flatness)
                }

                if !mesh.measure.isEmpty {
                    MeasurePanel(mesh: mesh, line: line)
                }

                if !mesh.profiles.isEmpty || !mesh.rows.isEmpty {
                    ProfilesPanel(mesh: mesh, line: line)
                }
            }
            .padding(16)
        }
        .onAppear { line.ask { $0.readBedMesh() } }
    }
}

private struct FlatnessPanel: View {
    let flatness: ShownFlatness

    var body: some View {
        Panel(title: "Flatness") {
            StateWords(words: flatness.word, tone: flatness.tone)
            Text(flatness.headline).font(.heading)

            ForEach(flatness.findings, id: \.self) { Text($0).font(.quiet) }

            Text(flatness.advice)
            Quiet(flatness.rule)
        }
    }
}
