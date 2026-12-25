import SwiftUI

struct Quiet: View {
    let words: String

    @Environment(\.paint) private var paint

    init(_ words: String) {
        self.words = words
    }

    var body: some View {
        Text(words)
            .font(.quiet)
            .foregroundStyle(paint.muted)
            .fixedSize(horizontal: false, vertical: true)
    }
}
