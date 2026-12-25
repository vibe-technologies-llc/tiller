import SwiftUI

struct Field: View {
    let label: String
    @Binding var text: String
    var example = ""
    var problem: String?
    var isSecret = false
    var font = Font.words
    var keyboard = UIKeyboardType.asciiCapable
    var enter = SubmitLabel.done
    var onEnter: () -> Void = {}
    var contentType: UITextContentType?

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        VStack(alignment: .leading, spacing: 4) {
            Text(label).font(.label).foregroundStyle(paint.muted).accessibilityHidden(true)
            entry
                .font(font)
                .keyboardType(keyboard)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .textContentType(contentType)
                .submitLabel(enter)
                .onSubmit(onEnter)
                .padding(.horizontal, 12)
                .frame(minHeight: 44)
                .background(paint.ground, in: shape)
                .overlay { shape.strokeBorder(problem == nil ? paint.border : paint.danger) }
                .accessibilityHint(problem ?? "")
                .privacySensitive(isSecret)

            if let problem {
                Text(problem).font(.quiet).foregroundStyle(paint.danger).accessibilityHidden(true)
            }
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
