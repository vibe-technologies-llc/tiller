import SwiftUI

struct OpenRow<Content: View>: View {
    let onOpen: () -> Void
    @ViewBuilder let content: Content

    var body: some View {
        Button(action: onOpen) {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) { content }
                    .multilineTextAlignment(.leading)

                Spacer(minLength: 0)
            }
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}
