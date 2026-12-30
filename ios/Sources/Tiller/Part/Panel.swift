import SwiftUI

struct Panel<Content: View>: View {
    let title: String
    var isOld = false
    @ViewBuilder let content: Content

    var body: some View {
        Card {
            HStack(alignment: .firstTextBaseline) {
                Text(title).font(.heading).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 12)

                if isOld {
                    Quiet("Not up to date")
                }
            }

            content
        }
    }
}

struct Card<Content: View>: View {
    var gap: CGFloat = 14
    @ViewBuilder let content: Content

    @Environment(\.paint) private var paint

    var body: some View {
        VStack(alignment: .leading, spacing: gap) { content }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(paint.panel, in: .card)
    }
}

struct Rule: View {
    @Environment(\.paint) private var paint

    var body: some View {
        paint.border.frame(height: 1).accessibilityHidden(true)
    }
}
