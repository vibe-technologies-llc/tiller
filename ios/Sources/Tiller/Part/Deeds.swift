import SwiftUI
import TillerMobile
import TillerPhone

struct Deeds: View {
    let buttons: [ShownButton]
    let presses: Presses

    var body: some View {
        ForEach(buttons.indices, id: \.self) { index in
            ActionButton(button: buttons[index], presses: presses, fillsItsRoom: true)
        }

        ForEach(reasons, id: \.self) { Quiet($0) }
    }

    private var reasons: [String] {
        buttons.compactMap(\.refused).reduce(into: []) { found, reason in
            if !found.contains(reason) {
                found.append(reason)
            }
        }
    }
}
