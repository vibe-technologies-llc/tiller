import SwiftUI
import TillerPhone

struct Notices: View {
    let line: Line

    var body: some View {
        VStack(spacing: 8) {
            if let trouble = line.presses.trouble {
                Notice(title: trouble, words: "", onDismiss: line.presses.forgetTheTrouble)
            }

            ForEach(line.showing.notices, id: \.id) { notice in
                Notice(title: notice.title, words: notice.words) {
                    line.ask { $0.dismiss(notice: notice.id) }
                }
            }
        }
        .padding(12)
    }
}

private struct Notice: View {
    let title: String
    let words: String
    let onDismiss: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 8)

        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.heading)

                if !words.isEmpty {
                    Quiet(words)
                }
            }
            .accessibilityElement(children: .combine)

            Spacer(minLength: 8)
            GlyphButton(glyph: .close, spoken: "Dismiss", onPress: onDismiss)
        }
        .padding(.leading, 16)
        .padding(.vertical, 6)
        .frame(maxWidth: 560)
        .background(paint.raised, in: shape)
        .overlay { shape.strokeBorder(paint.border) }
        .onAppear { AccessibilityNotification.Announcement("\(title). \(words)").post() }
    }
}
