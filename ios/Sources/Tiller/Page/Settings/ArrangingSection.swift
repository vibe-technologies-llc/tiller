import SwiftUI
import TillerMobile
import TillerPhone

struct ArrangingSection: View {
    let line: Line

    var body: some View {
        let arranging = line.showing.arranging

        Quiet(arranging.about)

        if let refused = arranging.refused {
            Quiet(refused)
        }

        column(arranging.first)
        column(arranging.second)

        Choice(
            label: arranging.widthLabel,
            names: arranging.widths.map(\.label),
            chosen: arranging.widths.firstIndex(where: \.isOn) ?? -1
        ) { chosen in
            line.presses.press(arranging.widths[chosen].choose.action)
        }
        .disabled(arranging.refused != nil)

        ActionButton(button: arranging.asUsual, presses: line.presses)
    }

    private func deed(_ button: ShownButton, glyph: Glyph) -> some View {
        GlyphButton(glyph: glyph, spoken: button.label, refused: button.refused) { line.presses.press(button.action) }
    }

    private func column(_ column: ShownArrangedColumn) -> some View {
        Panel(title: column.title) {
            if column.rows.isEmpty {
                Quiet(column.emptyWords)
            }

            ForEach(column.rows, id: \.title) { card in
                Beside {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(card.title).accessibilityLabel(card.spoken)

                        if let note = card.note {
                            Quiet(note)
                        }
                    }
                    .opacity(card.isHidden ? 0.6 : 1)
                    .frame(maxWidth: .infinity, alignment: .leading)

                    HStack(spacing: 0) {
                        deed(card.up, glyph: .up)
                        deed(card.down, glyph: .down)
                        deed(card.across, glyph: .across)
                        deed(card.showOrHide, glyph: card.isHidden ? .hidden : .shown)
                    }
                }
            }
        }
    }
}
