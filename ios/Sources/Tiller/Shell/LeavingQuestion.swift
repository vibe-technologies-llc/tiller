import SwiftUI
import TillerPhone

struct LeavingQuestion: View {
    let desk: Desk

    var body: some View {
        let question = desk.leaving

        Color.clear
            .allowsHitTesting(false)
            .sheetBelowTheHeader(question?.title ?? "", isShown: question != nil, onDismiss: desk.keepTheTransfers) {
                if let question {
                    Asking(
                        consequence: question.consequence,
                        yes: question.yes,
                        no: question.no,
                        onYes: desk.leaveAnyway,
                        onNo: desk.keepTheTransfers
                    )
                }
            }
    }
}
