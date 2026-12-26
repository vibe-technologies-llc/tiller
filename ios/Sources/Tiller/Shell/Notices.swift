import SwiftUI
import TillerPhone

struct Notices: View {
    private static let widest: CGFloat = 584

    let line: Line
    var isCramped = false

    var body: some View {
        if hasNotices {
            AsTallAsItsContent {
                VStack(spacing: isCramped ? 4 : 8) {
                    if let trouble = line.presses.trouble {
                        Notice(title: trouble, words: "", isCramped: isCramped, onDismiss: line.presses.forgetTheTrouble)
                    }

                    ForEach(line.showing.notices, id: \.id) { notice in
                        Notice(title: notice.title, words: notice.words, isCramped: isCramped) {
                            line.ask { $0.dismiss(notice: notice.id) }
                        }
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, isCramped ? 2 : 8)
            }
            .frame(maxWidth: Self.widest)
        }
    }

    private var hasNotices: Bool {
        line.presses.trouble != nil || !line.showing.notices.isEmpty
    }
}

private struct Notice: View {
    let title: String
    let words: String
    let isCramped: Bool
    let onDismiss: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 8)

        HStack(alignment: .top) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.heading)

                if !words.isEmpty {
                    Quiet(words)
                }
            }
            .padding(.vertical, isCramped ? 4 : 6)
            .accessibilityElement(children: .combine)

            Spacer(minLength: 8)
            GlyphButton(glyph: .close, spoken: "Dismiss", onPress: onDismiss)
        }
        .padding(.leading, 16)
        .frame(maxWidth: 560)
        .background(paint.raised, in: shape)
        .overlay { shape.strokeBorder(paint.border) }
        .onAppear { AccessibilityNotification.Announcement("\(title). \(words)").post() }
    }
}
