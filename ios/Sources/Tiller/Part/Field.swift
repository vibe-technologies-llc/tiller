import SwiftUI

struct Field: View {
    let label: String
    @Binding var text: String
    var example = ""
    var problem: String?
    var isSecret = false
    var isNamed = true
    var glyph: Glyph?
    var font = Font.words
    var keyboard = UIKeyboardType.asciiCapable
    var enter = SubmitLabel.done
    var onEnter: () -> Void = {}
    var contentType: UITextContentType?

    @Environment(\.paint) private var paint
    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if isNamed {
                Text(label).font(.label).foregroundStyle(paint.muted).accessibilityHidden(true)
            }

            HStack(spacing: 8) {
                if let glyph {
                    GlyphView(glyph).foregroundStyle(paint.muted)
                }

                entry
            }
                .font(font)
                .keyboardType(keyboard)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .textContentType(contentType)
                .submitLabel(enter)
                .onSubmit(onEnter)
                .focused($isFocused)
                .padding(.horizontal, 14)
                .frame(minHeight: 44)
                .background(paint.ground, in: .inside)
                .overlay { RoundedRectangle.inside.strokeBorder(rim) }
                .accessibilityHint(problem ?? "")
                .privacySensitive(isSecret)

            if let problem {
                Text(problem).font(.quiet).foregroundStyle(paint.danger).accessibilityHidden(true)
            }
        }
    }

    private var rim: Color {
        if problem != nil {
            paint.danger
        } else if isFocused {
            paint.accent
        } else {
            paint.border
        }
    }

    @ViewBuilder
    private var entry: some View {
        let prompt = Text(example).foregroundStyle(paint.muted)

        if isSecret {
            SecureField(label, text: $text, prompt: prompt)
        } else {
            TextField(label, text: $text, prompt: prompt)
        }
    }
}
