import SwiftUI
import TillerMobile

struct StateWords: View {
    let words: String
    let tone: ShownTone

    @Environment(\.paint) private var paint

    var body: some View {
        HStack(spacing: 6) {
            Circle().fill(paint.of(tone)).frame(width: 8, height: 8).accessibilityHidden(true)
            Quiet(words)
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.updatesFrequently)
    }
}
