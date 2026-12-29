import SwiftUI
import TillerMobile
import TillerPhone
import UIKit

struct TransferList: View {
    let transfers: Transfers
    let presses: Presses

    @Environment(\.paint) private var paint

    var body: some View {
        let shown = transfers.shown

        if !shown.rows.isEmpty {
            AsTallAsItsContent(mostHeight: 220) {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Quiet(shown.words)
                        Spacer(minLength: 8)

                        if !shown.isBusy {
                            PressButton(label: "Clear", look: .bare, onPress: transfers.putAway)
                        }
                    }

                    ForEach(shown.rows, id: \.id) { row in
                        HStack(spacing: 8) {
                            VStack(alignment: .leading, spacing: 4) {
                                if !row.name.isEmpty {
                                    Text(row.name).lineLimit(2)
                                }

                                Text(row.words).foregroundStyle(paint.of(row.tone))

                                if let fraction = row.fraction {
                                    ProgressView(value: fraction)
                                        .tint(paint.accent)
                                        .accessibilityLabel("Progress of \(row.name)")
                                }

                                if let name = transfers.savedAs[row.id] {
                                    Quiet("Saved as \(name)")
                                }
                            }
                            .accessibilityElement(children: .combine)

                            Spacer(minLength: 0)

                            if let print = row.print {
                                ActionButton(button: print, presses: presses, spoken: "Print \(row.name)")
                            }

                            if row.canBeCalledOff {
                                GlyphButton(glyph: .close, spoken: "Stop moving \(row.name)") {
                                    transfers.callOff(row.id)
                                }
                            }
                        }
                    }

                    if !transfers.savedAs.isEmpty {
                        Quiet("Finished files are in the Files app, under On My \(UIDevice.current.model) › tiller.")
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }

            Rule()
        }
    }
}
