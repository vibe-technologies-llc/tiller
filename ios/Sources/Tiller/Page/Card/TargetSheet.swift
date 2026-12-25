import SwiftUI
import TillerMobile
import TillerPhone

struct Target {
    let id: String
    let name: String
    let dial: ShownDial
    let turnOff: ShownButton?
}

struct TargetSheet: View {
    let target: Target
    let presses: Presses
    let onDone: () -> Void

    @SceneStorage private var typed: String
    @State private var problem: String?
    @FocusState private var isTyping: Bool

    init(target: Target, presses: Presses, onDone: @escaping () -> Void) {
        self.target = target
        self.presses = presses
        self.onDone = onDone
        _typed = SceneStorage(wrappedValue: "", "temperatures.typed.\(target.id)")
    }

    var body: some View {
        let dial = target.dial

        Field(
            label: "Target, \(dial.scale.unit)",
            text: $typed,
            example: (try? writtenNumber(scale: dial.scale, value: dial.value)) ?? "",
            problem: problem,
            font: .figures,
            keyboard: .decimalPad,
            onEnter: enter
        )
        .focused($isTyping)
        .onAppear { isTyping = true }
        .onChange(of: typed) { problem = nil }

        if let refused = dial.refused {
            Quiet(refused)
        }

        Beside {
            if let turnOff = target.turnOff {
                PressButton(label: "Turn off", refused: turnOff.refused, fillsItsRoom: true) {
                    presses.press(turnOff.action)
                    finish()
                }
            }

            PressButton(label: "Set", look: .primary, refused: dial.refused, fillsItsRoom: true, onPress: enter)
        }
    }

    private func enter() {
        switch try? readNumber(scale: target.dial.scale, text: typed) {
        case .fits(let value):
            presses.press(.tune(control: target.dial.control, value: value))
            finish()
        case .misfit(let words): problem = words
        case nil: break
        }
    }

    private func finish() {
        typed = ""
        onDone()
    }
}
