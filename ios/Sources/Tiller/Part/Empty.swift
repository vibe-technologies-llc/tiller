import SwiftUI

struct Empty<Below: View>: View {
    let glyph: Glyph
    let title: String
    let words: String
    @ViewBuilder let below: Below

    @Environment(\.paint) private var paint

    var body: some View {
        VStack(spacing: 8) {
            GlyphView(glyph).font(.largeTitle).foregroundStyle(paint.muted).padding(.bottom, 4)
            Text(title).font(.heading)
            Quiet(words)
            below
        }
        .multilineTextAlignment(.center)
        .padding(24)
        .frame(maxWidth: .infinity)
    }
}

extension Empty where Below == EmptyView {
    init(glyph: Glyph, title: String, words: String) {
        self.init(glyph: glyph, title: title, words: words) {}
    }
}
