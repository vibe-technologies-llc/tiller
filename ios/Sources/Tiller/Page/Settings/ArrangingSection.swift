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

    private func column(_ column: ShownArrangedColumn) -> some View {
        Panel(title: column.title) {
            if column.rows.isEmpty {
                Quiet(column.emptyWords)
            }

            ForEach(column.rows, id: \.title) { card in
                VStack(alignment: .leading, spacing: 4) {
                    Text(card.title).accessibilityLabel(card.spoken)

                    if let note = card.note {
                        Quiet(note)
                    }

                    Flow {
                        ForEach([card.up, card.down, card.across, card.showOrHide], id: \.label) { button in
                            ActionButton(button: button, presses: line.presses, spoken: "\(button.label): \(card.title)")
                        }
                    }
                }
                .opacity(card.isHidden ? 0.6 : 1)

                Rule()
            }
        }
    }
}
