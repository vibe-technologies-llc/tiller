import SwiftUI
import TillerMobile
import TillerPhone

struct ThemeEditor: View {
    private static let copy = "copy:"
    private static let change = "change:"

    let line: Line
    let editing: String
    let onDone: () -> Void

    @SceneStorage private var typed: TypedFields
    @State private var form: PrinterThemeForm?
    @State private var turn = 0

    init(line: Line, editing: String, onDone: @escaping () -> Void) {
        self.line = line
        self.editing = editing
        self.onDone = onDone
        _typed = SceneStorage(wrappedValue: TypedFields(), "settings.theme.typed.\(line.saved.id).\(editing)")
    }

    static func copying(_ id: String) -> String { copy + id }

    static func changing(_ id: String) -> String { change + id }

    var body: some View {
        _ = line.showing.heard
        _ = turn

        return VStack(alignment: .leading, spacing: 12) {
            if let form {
                fields(of: form, shown: form.shown())
            } else {
                Quiet("The theme is being read.")
                PressButton(label: "Cancel", onPress: finish)
            }
        }
        .onChange(of: line.showing.heard, initial: true) { open() }
        .onChange(of: form?.shown().isKept ?? false) { _, isKept in
            if isKept {
                finish()
            }
        }
    }

    @ViewBuilder
    private func fields(of form: PrinterThemeForm, shown: ShownThemeForm) -> some View {
        Text(shown.title).font(.heading).accessibilityAddTraits(.isHeader)
        Quiet(shown.about)

        Field(label: shown.nameLabel, text: binding(form, .name, key: "name"), keyboard: .default)

        Choice(label: shown.schemeLabel, names: shown.schemes, chosen: Int(shown.scheme)) {
            typed.fields["scheme"] = String($0)
            form.chooseScheme(scheme: UInt32($0))
            turn += 1
        }

        ThemeSample(tokens: shown.preview)

        if let faint = shown.faint {
            Quiet(faint)
        }

        ForEach(shown.groups, id: \.title) { group in
            Text(group.title).font(.heading).accessibilityAddTraits(.isHeader)

            ForEach(group.colours, id: \.slot) { colour in
                HStack(alignment: .bottom, spacing: 12) {
                    ColourSwatch(colour: colour.colour)

                    if case .colour(let token) = colour.slot {
                        Field(
                            label: colour.label,
                            text: binding(form, colour.slot, key: "colour.\(token)"),
                            problem: colour.problem,
                            font: .figures
                        )
                    }
                }
            }
        }

        FormButtons(
            back: shown.backLabel,
            save: shown.saveLabel,
            refused: shown.refused,
            isWaiting: shown.isWaiting,
            onBack: finish
        ) {
            line.save({ form.save() }) { turn += 1 }
        }
    }

    private func binding(_ form: PrinterThemeForm, _ slot: PrinterThemeText, key: String) -> Binding<String> {
        Binding(
            get: { form.text(slot: slot) },
            set: {
                typed.keep($0, as: key, isSecret: false)
                form.typeText(slot: slot, text: $0)
                turn += 1
            }
        )
    }

    private func open() {
        guard form == nil else { return }

        let id = String(editing.drop { $0 != ":" }.dropFirst())
        let opened =
            editing.hasPrefix(Self.copy) ? line.printer.copyTheme(id: id) : line.printer.changeTheme(id: id)

        guard let opened else { return }

        for (key, text) in typed.fields {
            if key == "name" {
                opened.typeText(slot: .name, text: text)
            } else if key == "scheme", let scheme = UInt32(text) {
                opened.chooseScheme(scheme: scheme)
            } else if let token = UInt32(key.dropFirst("colour.".count)) {
                opened.typeText(slot: .colour(token: token), text: text)
            }
        }

        form = opened
    }

    private func finish() {
        typed = TypedFields()
        onDone()
    }
}

private struct ColourSwatch: View {
    let colour: String

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        Color(css: colour)
            .frame(width: 44, height: 44)
            .clipShape(shape)
            .overlay { shape.strokeBorder(paint.border) }
            .accessibilityHidden(true)
    }
}

private struct ThemeSample: View {
    let tokens: [ShownToken]

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 8)

        VStack(alignment: .leading, spacing: 8) {
            Text("Words").foregroundStyle(token("text"))
            Text("Quiet words").font(.quiet).foregroundStyle(token("muted"))

            HStack(spacing: 8) {
                sample("Press", ink: token("accent-ink"), ground: token("accent"))
                sample("Stop", ink: token("ground"), ground: token("danger"))
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(token("panel"), in: shape)
        .padding(8)
        .background(token("ground"), in: shape)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("How it looks")
    }

    private func sample(_ words: String, ink: Color, ground: Color) -> some View {
        Text(words)
            .foregroundStyle(ink)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(ground, in: RoundedRectangle(cornerRadius: 6))
    }

    private func token(_ name: String) -> Color {
        tokens.first { $0.name == name }.map { Color(css: $0.colour) } ?? .primary
    }
}
