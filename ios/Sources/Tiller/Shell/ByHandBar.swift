import SwiftUI
import TillerMobile

struct ByHandBar: View {
    private static let old = 0.72

    let byHand: ShownByHand
    let onOpen: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 8)

        Button(action: onOpen) {
            Beside {
                Text(byHand.barSummary)
                    .font(.heading)
                    .monospacedDigit()
                    .foregroundStyle(paint.text)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)

                Text(byHand.barOpen)
                    .font(.heading)
                    .foregroundStyle(paint.accent)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .background(paint.panel, in: shape)
        .overlay { shape.strokeBorder(paint.accent) }
        .opacity(byHand.isOld ? Self.old : 1)
        .padding(.horizontal, 12)
        .padding(.top, 8)
        .padding(.bottom, 4)
    }
}
