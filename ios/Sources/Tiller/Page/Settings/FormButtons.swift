import SwiftUI
import TillerMobile

struct FormButtons: View {
    let back: String
    let save: String
    var refused: String?
    let isWaiting: Bool
    let onBack: () -> Void
    let onSave: () -> Void

    var body: some View {
        if let refused {
            Quiet(refused)
        }

        if isWaiting {
            Quiet("Saving…")
        }

        Flow {
            PressButton(label: back, onPress: onBack)
            PressButton(label: save, look: .primary, onPress: onSave)
        }
    }
}
