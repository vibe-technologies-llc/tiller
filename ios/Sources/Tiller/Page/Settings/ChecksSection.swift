import SwiftUI
import TillerMobile
import TillerPhone

struct ChecksSection: View {
    let line: Line

    @SceneStorage private var isAdding: Bool

    init(line: Line) {
        self.line = line
        _isAdding = SceneStorage(wrappedValue: false, "settings.test.\(line.saved.id)")
    }

    var body: some View {
        if isAdding {
            OwnTestScreen(line: line) { isAdding = false }
        } else {
            list
        }
    }

    @ViewBuilder
    private var list: some View {
        let settings = line.showing.settings

        if let refused = settings.refused {
            Quiet(refused)
        }

        ForEach(settings.checks, id: \.title) { check in
            VStack(alignment: .leading, spacing: 4) {
                HeldSwitch(name: check.title, isOn: check.isOn, button: check.switch, presses: line.presses)
                Quiet(check.about)
            }
        }

        Panel(title: settings.ownTests.title) {
            if let none = settings.ownTests.noneWords {
                Quiet(none)
            }

            ForEach(settings.ownTests.rows, id: \.title) { test in
                Text(test.title)
                ActionButton(button: test.delete, presses: line.presses, look: .danger, spoken: "Delete \(test.title)")
            }

            PressButton(label: settings.newTest.label, refused: settings.newTest.refused) {
                if settings.newTest.refused == nil {
                    isAdding = true
                }
            }
        }
    }
}

private struct OwnTestScreen: View {
    let line: Line
    let onDone: () -> Void

    var body: some View {
        FormScreen(
            line: line,
            name: "test",
            make: { line.printer.newOwnTest() },
            replay: replay,
            isKept: { $0.shown().isKept },
            onDone: onDone
        ) { form, typing, finish in
            fields(of: form, shown: form.shown(), typing: typing, finish: finish)
        }
    }

    @ViewBuilder
    private func fields(
        of form: PrinterOwnTestForm,
        shown: ShownOwnTestForm,
        typing: Typing,
        finish: @escaping () -> Void
    ) -> some View {
        Text(shown.title).font(.heading).accessibilityAddTraits(.isHeader)
        Quiet(shown.kindLabel)

        Flow {
            ForEach(shown.kinds.indices, id: \.self) { index in
                PressButton(
                    label: shown.kinds[index],
                    look: Int(shown.kind) == index ? .primary : .plain,
                    spoken: "\(shown.kindLabel): \(shown.kinds[index])"
                ) {
                    form.chooseKind(kind: UInt32(index))
                    typing.chose("kind", String(index))
                }
                .accessibilityAddTraits(Int(shown.kind) == index ? .isSelected : [])
            }
        }

        Field(
            label: shown.unit.isEmpty ? shown.kinds[Int(shown.kind)] : "\(shown.kinds[Int(shown.kind)]), \(shown.unit)",
            text: typing.text("text", get: { form.text() }, set: { form.typeText(text: $0) }),
            example: shown.example,
            keyboard: shown.unit.isEmpty ? .asciiCapable : .numbersAndPunctuation
        )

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

    private func replay(_ form: PrinterOwnTestForm, _ typed: [String: String]) {
        if let kind = typed["kind"].flatMap(UInt32.init) {
            form.chooseKind(kind: kind)
        }

        if let text = typed["text"] {
            form.typeText(text: text)
        }
    }
}
