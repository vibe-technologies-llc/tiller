import SwiftUI

struct Panel<Content: View>: View {
    let title: String
    var isOld = false
    @ViewBuilder let content: Content

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 8)

        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(title).font(.heading).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 12)

                if isOld {
                    Quiet("Not up to date")
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
            .frame(minHeight: 44)

            Rule()
            VStack(alignment: .leading, spacing: 12) { content }.padding(16)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(paint.panel, in: shape)
        .overlay { shape.strokeBorder(paint.border) }
    }
}

struct Rule: View {
    @Environment(\.paint) private var paint

    var body: some View {
        paint.border.frame(height: 1).accessibilityHidden(true)
    }
}
