import SwiftUI

struct WayBack: View {
    let title: String
    let to: String
    let onBack: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 0) {
                back.fixedSize().frame(maxWidth: .infinity, alignment: .leading)
                heading.fixedSize()
                Color.clear.frame(maxWidth: .infinity, maxHeight: 0)
            }

            HStack(spacing: 0) {
                back
                heading.frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(.trailing, 16)
        .padding(.bottom, 4)
    }

    private var heading: some View {
        Text(title).font(.heading).lineLimit(1).accessibilityAddTraits(.isHeader)
    }

    private var back: some View {
        Button(action: onBack) {
            HStack(spacing: 6) {
                GlyphView(.back).fontWeight(.semibold)
                Text(to).lineLimit(1)
            }
            .foregroundStyle(paint.accent)
            .padding(.horizontal, 16)
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Back to \(to)")
    }
}
