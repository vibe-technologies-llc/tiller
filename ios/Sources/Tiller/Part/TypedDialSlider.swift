import SwiftUI
import TillerMobile
import TillerPhone

struct TypedDialSlider: View {
    let name: String
    let dial: ShownDial
    let presses: Presses

    @State private var typed: String?
    @State private var held: Double?
    @FocusState private var isTyping: Bool

    var body: some View {
        VStack(spacing: 4) {
            Beside {
                Field(
                    label: "\(name), \(dial.scale.unit)",
                    text: Binding(get: { shown }, set: type),
                    problem: set?.problem,
                    font: .figures,
                    keyboard: .decimalPad,
                    onEnter: enter
                )
                .focused($isTyping)

                if let set {
                    PressButton(label: "Set", spoken: set.button.label, refused: set.button.refused, onPress: enter)
                }
            }

            ValueSlider(
                name: name,
                reported: dial.value,
                reportedShown: dial.shown,
                scale: dial.scale,
                refused: dial.refused,
                isHeaded: false,
                onHeld: hold
            ) { value, answered in
                presses.press(.tune(control: dial.control, value: value), answered: answered)
            }
        }
    }

    private var entry: TypedEntry {
        TypedEntry(typed: typed)
    }

    private var shown: String {
        entry.shown(reported: written(dial.value), held: held.map(written))
    }

    private var set: ShownTypedSetting? {
        try? typedSetting(dial: dial, text: entry.entered(reported: written(dial.value)))
    }

    private func written(_ value: Double) -> String {
        (try? writtenNumber(scale: dial.scale, value: value)) ?? ""
    }

    private func type(_ text: String) {
        typed = entry.typing(text, shown: shown).typed
    }

    private func hold(_ value: Double?) {
        typed = entry.dragged(to: value.map(written)).typed
        held = value
    }

    private func enter() {
        guard let set else { return }

        presses.press(set.button.action)
        typed = entry.sent(refused: set.button.refused).typed

        if set.button.refused == nil {
            isTyping = false
        }
    }
}
