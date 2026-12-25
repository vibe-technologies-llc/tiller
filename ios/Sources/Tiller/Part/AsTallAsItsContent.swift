import SwiftUI

struct AsTallAsItsContent<Content: View>: View {
    var mostHeight = CGFloat.infinity
    @ViewBuilder let content: Content

    @State private var height: CGFloat = 0

    var body: some View {
        ScrollView {
            content.onGeometryChange(for: CGFloat.self, of: \.size.height) { height = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: min(height, mostHeight))
    }
}
