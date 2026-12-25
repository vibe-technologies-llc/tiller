import SwiftUI
import TillerMobile
import TillerPhone

struct PresetsSection: View {
    private static let new = "new"

    let line: Line

    @SceneStorage private var editing: String?

    init(line: Line) {
        self.line = line
        _editing = SceneStorage("settings.preset.\(line.saved.id)")
    }

    var body: some View {
        if let editing {
            PresetScreen(line: line, id: editing == Self.new ? nil : editing) { self.editing = nil }
                .id(editing)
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

        if let none = settings.noPresetWords {
            Quiet(none)
        }

        ForEach(settings.presets, id: \.id) { preset in
            VStack(alignment: .leading, spacing: 6) {
                Text(preset.name)
                Quiet(preset.words)

                Flow {
                    ActionButton(button: preset.heat, presses: line.presses, spoken: preset.spoken)
                    PressButton(label: preset.changeLabel, spoken: "\(preset.changeLabel) \(preset.name)") {
                        editing = preset.id
                    }
                    ActionButton(
                        button: preset.delete,
                        presses: line.presses,
                        look: .danger,
                        spoken: "\(preset.delete.label) \(preset.name)"
                    )
                }

                Rule()
            }
        }

        PressButton(label: settings.newPreset.label, look: .primary, refused: settings.newPreset.refused) {
            if settings.newPreset.refused == nil {
                editing = Self.new
            }
        }

        if let refused = settings.newPreset.refused {
            Quiet(refused)
        }

        if !settings.offered.rows.isEmpty {
            Panel(title: settings.offered.title) {
                ForEach(settings.offered.rows.indices, id: \.self) { index in
                    let offered = settings.offered.rows[index]

                    VStack(alignment: .leading, spacing: 4) {
                        Text(offered.name)
                        Quiet("\(offered.from): \(offered.words)")

                        if let note = offered.note {
                            Quiet(note)
                        }

                        ActionButton(
                            button: offered.take,
                            presses: line.presses,
                            spoken: "\(offered.take.label) \(offered.name) from \(offered.from)"
                        )
                    }
                }

                if let all = settings.offered.takeAll {
                    ActionButton(button: all, presses: line.presses)
                }
            }
        }
    }
}

private struct PresetScreen: View {
    let line: Line
    let id: String?
    let onDone: () -> Void

    var body: some View {
        FormScreen(
            line: line,
            name: "preset.\(id ?? "new")",
            make: { id.map { line.printer.changePreset(id: $0) } ?? line.printer.newPreset() },
            replay: replay,
            isKept: { $0.shown().isKept },
            onDone: onDone
        ) { form, typing, finish in
            fields(of: form, shown: form.shown(), typing: typing, finish: finish)
        }
    }

    @ViewBuilder
    private func fields(
        of form: PrinterPresetForm,
        shown: ShownPresetForm,
        typing: Typing,
        finish: @escaping () -> Void
    ) -> some View {
        Text(shown.title).font(.heading).accessibilityAddTraits(.isHeader)
        Quiet(shown.about)

        Field(
            label: shown.nameLabel,
            text: binding(form, .name, key: "name", typing),
            example: shown.nameExample,
            keyboard: .default
        )

        ForEach(shown.heaters, id: \.slot) { heater in
            if case .heater(let index) = heater.slot {
                Field(
                    label: heater.label,
                    text: binding(form, heater.slot, key: "heater.\(index)", typing),
                    example: heater.example,
                    problem: heater.problem,
                    font: .figures,
                    keyboard: .numbersAndPunctuation
                )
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
        _ form: PrinterPresetForm,
        _ slot: PrinterPresetText,
        key: String,
        _ typing: Typing
    ) -> Binding<String> {
        typing.text(key, get: { form.text(slot: slot) }, set: { form.typeText(slot: slot, text: $0) })
    }

    private func replay(_ form: PrinterPresetForm, _ typed: [String: String]) {
        for (key, text) in typed {
            if key == "name" {
                form.typeText(slot: .name, text: text)
            } else if let heater = UInt32(key.dropFirst("heater.".count)) {
                form.typeText(slot: .heater(heater: heater), text: text)
            }
        }
    }
}
