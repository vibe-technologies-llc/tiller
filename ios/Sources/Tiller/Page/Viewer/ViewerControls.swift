import SwiftUI
import TillerMobile
import TillerPhone

struct ViewerControls: View {
    private static let layerSteps: Set<PrinterViewerStep> = [.layerUp, .layerDown]

    let page: ShownViewerPage
    let open: ShownOpenFile
    let viewing: Viewing

    @SceneStorage("viewer.isChoosingColours") private var isChoosingColours = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline) {
                    Text(open.name).font(.heading).accessibilityAddTraits(.isHeader)
                    Spacer(minLength: 12)

                    if page.isOld {
                        Quiet("Not up to date")
                    }
                }

                if !open.folder.isEmpty {
                    Quiet(open.folder)
                }
            }

            LayerControls(page: page, open: open, viewing: viewing)

            Flow {
                ForEach(open.steps.filter { !Self.layerSteps.contains($0.step) }, id: \.step) { step in
                    PressButton(label: step.label, refused: step.refused) { viewing.step(step.step) }
                }

                PressButton(label: "Colours") { isChoosingColours = true }
            }

            ForEach(open.notes, id: \.self) { Quiet($0) }

            ForEach(open.offers, id: \.label) { ViewerOfferButton(offer: $0, viewing: viewing) }
        }
        .onChange(of: page.isOld) {
            if page.isOld {
                AccessibilityNotification.Announcement("Not up to date").post()
            }
        }
        .sheetBelowTheHeader("Colours", isShown: isChoosingColours, onDismiss: { isChoosingColours = false }) {
            ColoursSheet(open: open, viewing: viewing)
            PressButton(label: "Close", fillsItsRoom: true) { isChoosingColours = false }
        }
    }
}
