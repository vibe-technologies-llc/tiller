import SwiftUI
import TillerMobile
import TillerPhone

struct MacrosCard: View {
    let title: String
    let line: Line

    @SceneStorage("macros.open") private var open: String?

    var body: some View {
        let macros = line.showing.macros
        let known = macros.first { $0.name == open }

        Panel(title: title, isOld: line.showing.standing.isOld) {
            ForEach(macros, id: \.name) { known in
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(known.name).font(.figures)

                        if let description = known.description {
                            Quiet(description)
                        }
                    }
                    .accessibilityElement(children: .combine)

                    Spacer(minLength: 0)
                    MacroDeeds(known: known, presses: line.presses) { open = known.name }
                }
            }
        }
        .sheetBelowTheHeader(known?.name ?? "", isShown: known != nil, onDismiss: { open = nil }) {
            if let known {
                MacroSheet(known: known, line: line) { open = nil }
            }
        }
    }
}

private struct MacroDeeds: View {
    let known: ShownMacro
    let presses: Presses
    let onOpen: () -> Void

    var body: some View {
        HStack(spacing: 4) {
            if !known.parameters.isEmpty {
                GlyphButton(glyph: .parameters, spoken: "Parameters of \(known.name)", onPress: onOpen)
            }

            ActionButton(button: known.run, presses: presses, label: "Run", spoken: "Run \(known.name)")
        }
    }
}
