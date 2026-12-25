import SwiftUI
import TillerMobile
import TillerPhone

struct DialSlider: View {
    let name: String
    let dial: ShownDial
    let presses: Presses
    var aside: String?

    @State private var held: Double?

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Text(name)
                Spacer(minLength: 0)

                if let aside {
                    Quiet(aside)
                }

                Text(shown).font(.figures)
            }
            .accessibilityHidden(true)

            if dial.scale.lowest < dial.scale.highest {
                slider
            }
        }
        .opacity(dial.refused == nil ? 1 : 0.45)
    }

    private var slider: some View {
        Slider(value: Binding(get: { held ?? dial.value }, set: hold), in: dial.scale.lowest...dial.scale.highest) {
            Text(name)
        } onEditingChanged: { isHeld in
            if !isHeld {
                letGo()
            }
        }
        .frame(minHeight: 44)
        .disabled(dial.refused != nil)
        .accessibilityValue([shown, aside, dial.refused].compactMap(\.self).joined(separator: ". "))
        .accessibilityAdjustableAction { direction in
            step(direction == .increment ? 1 : -1)
        }
    }

    private var shown: String {
        held.flatMap { try? showNumber(scale: dial.scale, value: $0) } ?? dial.shown
    }

    private func hold(_ value: Double) {
        held = try? stepNumber(scale: dial.scale, value: value, steps: 0)
    }

    private func step(_ steps: Double) {
        held = try? stepNumber(scale: dial.scale, value: held ?? dial.value, steps: steps)
        letGo()
    }

    private func letGo() {
        if let held {
            presses.press(.tune(control: dial.control, value: held)) { self.held = nil }
        }
    }
}
