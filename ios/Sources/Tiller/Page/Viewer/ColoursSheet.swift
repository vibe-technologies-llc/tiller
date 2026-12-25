import SwiftUI
import TillerMobile
import TillerPhone

struct ColoursSheet: View {
    let open: ShownOpenFile
    let viewing: Viewing

    var body: some View {
        let isOneAlone = open.legend.contains { !$0.isShown }

        Choice(label: open.face.label, names: open.face.options, chosen: Int(open.face.chosen)) {
            viewing.lookFrom(face: $0)
        }

        Choice(label: open.colouring.label, names: open.colouring.options, chosen: Int(open.colouring.chosen)) {
            viewing.colourBy($0)
        }

        VStack(spacing: 0) {
            ForEach(Array(open.legend.enumerated()), id: \.offset) { index, entry in
                LegendRow(entry: entry, isAlone: isOneAlone && entry.isShown) { viewing.showAlone(entry: index) }
            }
        }

        Quiet(open.showAloneHint)

        Toggle(open.movesLabel, isOn: Binding(get: { open.showsMoves }, set: viewing.showMoves))
            .frame(minHeight: 44)
    }
}

private struct LegendRow: View {
    let entry: ShownLegendEntry
    let isAlone: Bool
    let onPress: () -> Void

    var body: some View {
        Button(action: onPress) {
            HStack(spacing: 12) {
                RoundedRectangle(cornerRadius: 3)
                    .fill(Color(css: entry.colour))
                    .frame(width: 16, height: 16)
                    .accessibilityHidden(true)
                Text(entry.name).multilineTextAlignment(.leading)
                Spacer(minLength: 0)
                Text(entry.share).font(.figures)
            }
            .frame(minHeight: 44)
            .contentShape(.rect)
            .opacity(entry.isShown ? 1 : 0.45)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isAlone ? .isSelected : [])
    }
}
