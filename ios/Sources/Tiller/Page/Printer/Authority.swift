import SwiftUI
import TillerMobile
import TillerPhone

struct Authority: View {
    private static let none = ""

    let chosen: String?
    let onChosen: (String) -> Void

    @Environment(\.paint) private var paint
    @State private var misfit: String?

    var body: some View {
        if chosen == nil {
            Quiet(
                "Only for a printer behind https with a certificate authority of your own. Copy the text of its file, "
                    + "from BEGIN CERTIFICATE on, and paste it here. tiller trusts it for this printer alone."
            )
        } else {
            Quiet("A certificate authority of its own is trusted for this printer alone.")
        }

        if let misfit {
            Text(misfit).font(.quiet).foregroundStyle(paint.danger)
        }

        if chosen == nil {
            PasteButton(payloadType: String.self) { texts in
                Task { @MainActor in look(at: texts.joined(separator: "\n")) }
            }
            .frame(minHeight: 44)
            .accessibilityLabel("Paste the authority")
        } else {
            PressButton(label: "Forget the authority", look: .bare) { onChosen(Self.none) }
        }
    }

    private func look(at text: String) {
        do {
            try checkAuthority(pem: text)
            misfit = nil
            onChosen(text)
        } catch {
            misfit = (error as? MobileError)?.words ?? error.localizedDescription
        }
    }
}
