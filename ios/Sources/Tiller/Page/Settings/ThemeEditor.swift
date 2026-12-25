import SwiftUI
import TillerMobile
import TillerPhone

struct ThemeEditor: View {
    private static let copy = "copy:"
    private static let change = "change:"

    let line: Line
    let editing: String
    let onDone: () -> Void

    static func copying(_ id: String) -> String { copy + id }

    static func changing(_ id: String) -> String { change + id }

    var body: some View {
        FormScreen(
            line: line,
            name: "theme.\(editing)",
            make: open,
            replay: replay,
            isKept: { $0.shown().isKept },
            onDone: onDone
        ) { form, typing, finish in
            fields(of: form, shown: form.shown(), typing: typing, finish: finish)
        }
    }

    @ViewBuilder
    private func fields(
        of form: PrinterThemeForm,
        shown: ShownThemeForm,
        typing: Typing,
        finish: @escaping () -> Void
    ) -> some View {
        Text(shown.title).font(.heading).accessibilityAddTraits(.isHeader)
        Quiet(shown.about)

        Field(label: shown.nameLabel, text: binding(form, .name, key: "name", typing), keyboard: .default)

        Choice(label: shown.schemeLabel, names: shown.schemes, chosen: Int(shown.scheme)) {
            form.chooseScheme(scheme: UInt32($0))
            typing.chose("scheme", String($0))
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
                            text: binding(form, colour.slot, key: "colour.\(token)", typing),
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
            line.save({ form.save() }, answered: typing.redraw)
        }
    }

    private func binding(
        _ form: PrinterThemeForm,
        _ slot: PrinterThemeText,
        key: String,
        _ typing: Typing
    ) -> Binding<String> {
        typing.text(key, get: { form.text(slot: slot) }, set: { form.typeText(slot: slot, text: $0) })
    }

    private func open() -> PrinterThemeForm? {
        let id = String(editing.drop { $0 != ":" }.dropFirst())

        return editing.hasPrefix(Self.copy) ? line.printer.copyTheme(id: id) : line.printer.changeTheme(id: id)
    }

    private func replay(_ form: PrinterThemeForm, _ typed: [String: String]) {
        for (key, text) in typed {
            if key == "name" {
                form.typeText(slot: .name, text: text)
            } else if key == "scheme", let scheme = UInt32(text) {
                form.chooseScheme(scheme: scheme)
            } else if let token = UInt32(key.dropFirst("colour.".count)) {
                form.typeText(slot: .colour(token: token), text: text)
            }
        }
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
