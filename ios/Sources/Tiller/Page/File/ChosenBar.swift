import SwiftUI
import TillerMobile
import TillerPhone

struct ChosenBar: View {
    let chosen: ShownChosen
    let presses: Presses
    let onDownload: () -> Void
    let onMove: () -> Void
    let onDone: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Quiet(chosen.words)
                Spacer(minLength: 8)
                PressButton(label: "Done", look: .bare, onPress: onDone)
            }

            if !chosen.items.isEmpty {
                Flow {
                    ForEach(chosen.deeds, id: \.deed) { deed in
                        PressButton(
                            label: deed.label,
                            look: deed.deed == .delete ? .danger : .plain,
                            refused: deed.refused,
                            onPress: { press(deed) }
                        )
                    }
                }
            }

            ForEach(reasons, id: \.self) { Quiet($0) }
        }
        .padding(.horizontal, 16)
        .padding(.bottom, 8)
    }

    private var reasons: [String] {
        chosen.deeds.compactMap(\.refused).reduce(into: []) { found, reason in
            if !found.contains(reason) {
                found.append(reason)
            }
        }
    }

    private func press(_ deed: ShownFileDeed) {
        if let action = deed.action {
            presses.press(action)
        } else if deed.refused != nil {
            return
        } else if deed.deed == .download {
            onDownload()
        } else if deed.deed == .move {
            onMove()
        }
    }
}
