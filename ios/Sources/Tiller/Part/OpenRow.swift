import SwiftUI

struct OpenRow<Content: View>: View {
    var glyph: Glyph?
    let onOpen: () -> Void
    @ViewBuilder let content: Content

    @Environment(\.paint) private var paint

    var body: some View {
        Button(action: onOpen) {
            HStack(spacing: 14) {
                if let glyph {
                    GlyphView(glyph).font(.title3).foregroundStyle(paint.accent).frame(width: 28)
                }

                VStack(alignment: .leading, spacing: 2) { content }
                    .multilineTextAlignment(.leading)

                Spacer(minLength: 0)
                GlyphView(.further).font(.footnote.weight(.semibold)).foregroundStyle(paint.muted)
            }
            .frame(minHeight: 48)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}
