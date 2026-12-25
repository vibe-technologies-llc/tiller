import SwiftUI
import TillerMobile
import TillerPhone

struct HeldSwitch: View {
    let name: String
    let isOn: Bool
    let button: ShownButton
    let presses: Presses

    var body: some View {
        Toggle(name, isOn: Binding(get: { isOn }, set: { _ in presses.press(button.action) }))
            .frame(minHeight: 44)
            .opacity(button.refused == nil ? 1 : 0.45)
            .accessibilityHint(button.refused ?? "")
    }
}
