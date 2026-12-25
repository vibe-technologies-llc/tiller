import SwiftUI

struct Field: View {
    let label: String
    @Binding var text: String
    var example = ""
    var problem: String?
    var font = Font.words
    var keyboard = UIKeyboardType.asciiCapable
    var enter = SubmitLabel.done
    var onEnter: () -> Void = {}

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        VStack(alignment: .leading, spacing: 4) {
            Text(label).font(.label).foregroundStyle(paint.muted).accessibilityHidden(true)
            TextField(label, text: $text, prompt: Text(example).foregroundStyle(paint.muted))
                .font(font)
                .keyboardType(keyboard)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .submitLabel(enter)
                .onSubmit(onEnter)
                .padding(.horizontal, 12)
                .frame(minHeight: 44)
                .background(paint.ground, in: shape)
                .overlay { shape.strokeBorder(problem == nil ? paint.border : paint.danger) }
                .accessibilityHint(problem ?? "")

            if let problem {
                Text(problem).font(.quiet).foregroundStyle(paint.danger).accessibilityHidden(true)
            }
        }
    }
}
