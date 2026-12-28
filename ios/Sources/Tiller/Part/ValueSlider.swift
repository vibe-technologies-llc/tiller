import SwiftUI
import TillerMobile

struct ValueSlider: View {
    let name: String
    let reported: Double
    let reportedShown: String
    let scale: ShownScale
    var refused: String?
    var aside: String?
    var isHeaded = true
    var onHeld: (Double?) -> Void = { _ in }
    let send: (Double, @escaping @MainActor @Sendable () -> Void) -> Void

    @State private var held: Double?

    var body: some View {
        VStack(spacing: 0) {
            if isHeaded {
                HStack(spacing: 12) {
                    Text(name)
                    Spacer(minLength: 0)

                    if let aside {
                        Quiet(aside)
                    }

                    Text(shown).font(.figures)
                }
                .accessibilityHidden(true)
            }

            if scale.lowest < scale.highest {
                slider
            }
        }
        .opacity(refused == nil ? 1 : 0.45)
    }

    private var slider: some View {
        Slider(value: Binding(get: { held ?? reported }, set: hold), in: scale.lowest...scale.highest) {
            Text(name)
        } onEditingChanged: { isHeld in
            if !isHeld {
                letGo()
            }
        }
        .frame(minHeight: 44)
        .disabled(refused != nil)
        .accessibilityValue([shown, aside, refused].compactMap(\.self).joined(separator: ". "))
        .accessibilityAdjustableAction { direction in
            step(direction == .increment ? 1 : -1)
        }
    }

    private var shown: String {
        held.flatMap { try? showNumber(scale: scale, value: $0) } ?? reportedShown
    }

    private func hold(_ value: Double) {
        held = try? stepNumber(scale: scale, value: value, steps: 0)
        onHeld(held)
    }

    private func step(_ steps: Double) {
        held = try? stepNumber(scale: scale, value: held ?? reported, steps: steps)
        onHeld(held)
        letGo()
    }

    private func letGo() {
        if let held {
            send(held) {
                self.held = nil
                onHeld(nil)
            }
        }
    }
}
